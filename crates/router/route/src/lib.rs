//! IPv4 selection from confirmed interface snapshots. No kernel route operations.
#[cfg(test)]
mod differential;
mod impact;
mod select;
use impact::{Intent, Pending};
use nos_model_interface::InterfaceTable;
use nos_model_interface::status::{Report as InterfaceReport, SyncState};
use nos_model_route::{Entry, NextHop, Prefix, RibTable, StaticRoute, StaticRouteConfigTable};
use nos_platform::{
    config::tables::{ConfigError, ConfigSubscription, ConfigTable, ConfigTables, Registration},
    data::{
        Mutation, OrderedReader, PatriciaTrie, Poisoned, PrefixReader, ReadHandle,
        SubscriptionUpdate, Tables, WriteHandle,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroUsize,
    sync::Arc,
};
use tokio::sync::{oneshot, watch};

type Rib = BTreeMap<Prefix, Entry>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Unreachable,
    Local,
    Network,
    Broadcast,
    Ambiguous,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Configured,
    Unresolved(Reason),
    NotSelected(NextHop),
    Selected(NextHop),
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Sync {
    #[default]
    Starting,
    Waiting(SyncState),
    Computing,
    Ready,
    Stopped,
}
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub sync: Sync,
    pub config_version: Option<u64>,
    pub interface_version: Option<u64>,
    pub rib_version: u64,
    pub calculations: u64,
    pub changes: u64,
    pub resyncs: u64,
}
#[derive(Clone, Default)]
struct View {
    report: Report,
    decisions: BTreeMap<StaticRoute, Decision>,
}
pub type RibWriter = WriteHandle<RibTable, PatriciaTrie<Prefix, Entry>>;

/// Both capabilities refer to the same live table. No cursor or snapshot is retained.
#[derive(Clone)]
pub struct RibReader {
    ordered: OrderedReader<RibTable>,
    prefixes: PrefixReader<RibTable>,
}
impl RibReader {
    pub fn ordered(&self) -> &OrderedReader<RibTable> {
        &self.ordered
    }
    /// Live ordered page. Resume strictly after the returned key, even if deleted.
    /// A missing continuation means this read reached the end of the table.
    pub fn page(
        &self,
        after: Option<Prefix>,
        size: usize,
    ) -> Result<(Vec<Entry>, Option<Prefix>), &'static str> {
        use std::ops::Bound::Unbounded;
        if !(1..=1024).contains(&size) {
            return Err("page size must be 1..1024");
        }
        let mut rows = Vec::with_capacity(size);
        let mut last = None;
        // Look ahead under the same guard without cloning the extra row.
        let page = self
            .ordered
            .page(
                (Unbounded, Unbounded),
                after.as_ref(),
                NonZeroUsize::new(size + 1).unwrap(),
                |key, row| {
                    if rows.len() < size {
                        rows.push(row.clone());
                        last = Some(*key);
                    }
                },
            )
            .map_err(|_| "RIB unavailable")?;
        Ok((rows, if page.count > size { last } else { None }))
    }
    pub fn prefixes(&self) -> &PrefixReader<RibTable> {
        &self.prefixes
    }
}

/// The directory is private to this one registration and discarded before startup.
pub fn create_rib() -> (RibWriter, RibReader) {
    let mut tables = Tables::new();
    let writer = tables
        .create_ordered_prefix::<RibTable, _>(PatriciaTrie::default())
        .expect("fresh directory");
    let ordered = tables.require_ordered::<RibTable>();
    let prefixes = tables.require_prefix::<RibTable>();
    let views = tables
        .prepare()
        .expect("both capabilities registered above");
    (
        writer,
        RibReader {
            ordered: views.reader(&ordered).expect("same directory"),
            prefixes: views.reader(&prefixes).expect("same directory"),
        },
    )
}

#[derive(Clone)]
pub struct Query {
    reader: RibReader,
    view: watch::Receiver<View>,
}
#[derive(Clone)]
pub struct Status(watch::Receiver<View>);
impl Status {
    pub fn current(&self) -> Report {
        self.0.borrow().report.clone()
    }
    pub fn snapshot(&mut self) -> Report {
        self.0.borrow_and_update().report.clone()
    }
    pub fn closed(&self) -> bool {
        self.0.has_changed().is_err()
    }
    pub async fn changed(&mut self) -> bool {
        self.0.changed().await.is_ok()
    }
}
impl Query {
    pub fn reader(&self) -> &RibReader {
        &self.reader
    }

    pub fn subscribe(&self) -> Status {
        Status(self.view.clone())
    }
    pub fn report(&self) -> Report {
        self.view.borrow().report.clone()
    }
    /// Check report().sync and the RIB version when combining separate reads.
    pub fn all(&self) -> Result<Vec<Entry>, Poisoned> {
        let mut rows = Vec::new();
        self.reader.ordered.range(
            (std::ops::Bound::Unbounded, std::ops::Bound::Unbounded),
            NonZeroUsize::MAX,
            |_, e| rows.push(e.clone()),
        )?;
        Ok(rows)
    }
    pub fn get(&self, key: Prefix) -> Result<Option<Entry>, Poisoned> {
        self.reader.ordered.with_entry(&key, |e| e.cloned())
    }
    pub fn statics(&self) -> Arc<BTreeMap<StaticRoute, Decision>> {
        // Snapshot cost belongs to the explicit full query. A retained snapshot
        // must never force the next one-key update to clone the decision tree.
        Arc::new(self.view.borrow().decisions.clone())
    }
}

/// The product replaces both handles together on an Interface restart.
#[derive(Clone)]
pub struct Input {
    pub table: ReadHandle<InterfaceTable>,
    pub status: watch::Receiver<InterfaceReport>,
}
#[derive(Debug)]
pub enum Error {
    Table,
    ConfigClosed,
    Subscription(ConfigError),
}
impl From<Poisoned> for Error {
    fn from(_: Poisoned) -> Self {
        Self::Table
    }
}

pub fn register_config(
    b: &mut ConfigTables,
) -> Result<Registration<StaticRouteConfigTable>, ConfigError> {
    b.register_persistent::<StaticRouteConfigTable, _>(
        BTreeMap::new(),
        StaticRouteConfigTable::check,
    )
}
pub struct Manager {
    config: ConfigSubscription<StaticRouteConfigTable>,
    inputs: watch::Receiver<Input>,
    capacity: NonZeroUsize,
    writer: RibWriter,
    reader: RibReader,
    view: watch::Sender<View>,
    published: Rib,
}

impl Manager {
    /// Subscribe to running configuration and own a fresh RIB.
    pub fn prepare(
        config: &ConfigTable<StaticRouteConfigTable>,
        inputs: watch::Receiver<Input>,
    ) -> Result<(Self, Query), Error> {
        let capacity = NonZeroUsize::new(256).unwrap();
        let subscription = config.subscribe(capacity).map_err(Error::Subscription)?;
        let (writer, reader) = create_rib();
        Self::new(subscription, inputs, capacity, writer, reader)
    }

    pub fn new(
        config: ConfigSubscription<StaticRouteConfigTable>,
        inputs: watch::Receiver<Input>,
        capacity: NonZeroUsize,
        writer: RibWriter,
        reader: RibReader,
    ) -> Result<(Self, Query), Error> {
        let mut published = Rib::new();
        reader.ordered.with_all(|p, e| {
            published.insert(*p, e.clone());
        })?;
        let (view, rx) = watch::channel(View::default());
        let mut manager = Self {
            config,
            inputs,
            capacity,
            writer,
            reader: reader.clone(),
            view,
            published,
        };
        manager.publish(Rib::new())?;
        Ok((manager, Query { reader, view: rx }))
    }
    pub async fn run(mut self, stop: oneshot::Receiver<()>) -> Result<(), Error> {
        tokio::select! {
            biased;
            _ = stop => Ok(()),
            result = self.drive() => result,
        }
    }
    async fn drive(&mut self) -> Result<(), Error> {
        let mut intent = Intent::default();
        let mut pending = Pending::default();
        let mut version = intent.refresh(&mut self.config, &mut pending).await?;
        let mut can_replace = true;
        loop {
            let mut input = self.inputs.borrow_and_update().clone();
            let mut changes = input.table.subscribe(self.capacity)?;
            let mut interfaces = impact::Interfaces::default();
            let mut closed = false;
            let mut dirty = true;
            let mut previous: Option<(SyncState, u64)> = None;
            let mut overflow = false;
            loop {
                let (mut sync, epoch) = {
                    let status = input.status.borrow_and_update();
                    (status.sync.clone(), status.recoveries)
                };
                if closed || input.status.has_changed().is_err() {
                    closed = true;
                    sync = SyncState::Stopped;
                }
                let state = (sync.clone(), epoch);
                let changed = previous.as_ref() != Some(&state);
                if changed || dirty {
                    let routes = &intent.routes;
                    if sync == SyncState::Ready {
                        // watch can coalesce Lost -> Ready. A new recovery epoch
                        // invalidates the old answers even if the rows are identical.
                        if previous
                            .as_ref()
                            .is_some_and(|(old, id)| *old == SyncState::Ready && *id != epoch)
                        {
                            self.withdraw(routes, version, SyncState::Starting)?;
                        }
                        self.view.send_modify(|v| v.report.sync = Sync::Computing);
                        pending.full |= changed || overflow;
                        let table_version =
                            interfaces.refresh(&input, &mut changes, &intent, &mut pending)?;
                        let affected = (!pending.full).then_some(&pending.affected);
                        let (rib, decisions) = interfaces.topology.select(routes, affected);
                        // Never publish a result across a known loss of validity or input replacement.
                        let valid = {
                            let latest = input.status.borrow();
                            latest.sync == SyncState::Ready && latest.recoveries == epoch
                        };
                        if !valid
                            || input.status.has_changed().is_err()
                            || matches!(self.inputs.has_changed(), Ok(true))
                        {
                            self.withdraw(routes, version, SyncState::Starting)?;
                            if matches!(self.inputs.has_changed(), Ok(true)) {
                                break;
                            }
                            previous = None;
                            continue;
                        }
                        if let Some(keys) = affected {
                            self.publish_delta(keys, rib)?;
                        } else {
                            self.publish(rib)?;
                        }
                        self.view.send_modify(|v| {
                            v.report.sync = Sync::Ready;
                            v.report.config_version = Some(version);
                            v.report.interface_version = Some(table_version);
                            v.report.calculations += 1;
                            v.report.resyncs += u64::from(overflow);
                            if pending.full {
                                v.decisions = decisions;
                            } else {
                                for r in &pending.removed {
                                    v.decisions.remove(r);
                                }
                                v.decisions.extend(decisions);
                            }
                        });
                    } else if changed || pending.full {
                        self.withdraw(routes, version, sync.clone())?;
                    } else {
                        // Already withdrawn. Only update the changed configuration keys.
                        self.view.send_modify(|v| {
                            for r in &pending.removed {
                                v.decisions.remove(r);
                            }
                            for r in &pending.added {
                                v.decisions.insert(*r, Decision::Configured);
                            }
                            v.report.config_version = Some(version);
                        });
                    }
                    pending = Pending::default();
                    dirty = false;
                    overflow = false;
                    previous = Some(state);
                }
                tokio::select! {
                    replacement = self.inputs.changed(), if can_replace => {
                        if replacement.is_ok() {
                            self.withdraw(&intent.routes,version, SyncState::Starting)?;
                            break;
                        }
                        can_replace = false;
                    },
                    next = intent.refresh(&mut self.config,&mut pending) => {
                        version=next?;
                        dirty=true;
                    },
                    event = input.status.changed(), if !closed => closed = event.is_err(),
                    update = changes.next(), if sync == SyncState::Ready && !closed => {
                        match update? {
                            SubscriptionUpdate::Closed => closed = true,
                            SubscriptionUpdate::ResyncRequired => {
                                dirty = true;
                                overflow = true;
                            },
                            SubscriptionUpdate::Changes { keys, version } => {
                                interfaces.batch=Some((keys.into_iter().collect(),version));
                                dirty = true;
                            },
                        }
                    }
                }
            }
        }
    }

    fn withdraw(
        &mut self,
        routes: &BTreeSet<StaticRoute>,
        version: u64,
        sync: SyncState,
    ) -> Result<(), Error> {
        self.view.send_modify(|v| {
            v.report.sync = Sync::Waiting(sync);
            v.report.config_version = Some(version);
            v.report.interface_version = None;
            v.decisions = routes.iter().map(|r| (*r, Decision::Configured)).collect();
        });
        self.publish(Rib::new())
    }
    fn publish_delta(&mut self, keys: &BTreeSet<Prefix>, mut selected: Rib) -> Result<(), Error> {
        let mut ops = Vec::new();
        for p in keys {
            match selected.remove(p) {
                Some(row) if self.published.get(p) != Some(&row) => {
                    self.published.insert(*p, row.clone());
                    ops.push(Mutation::Upsert(*p, row));
                }
                None if self.published.remove(p).is_some() => ops.push(Mutation::Remove(*p)),
                _ => {}
            }
        }
        self.apply(ops)
    }

    fn publish(&mut self, rib: Rib) -> Result<(), Error> {
        let mut ops = Vec::new();
        for p in self.published.keys().filter(|p| !rib.contains_key(*p)) {
            ops.push(Mutation::Remove(*p));
        }
        for (p, e) in &rib {
            if self.published.get(p) != Some(e) {
                ops.push(Mutation::Upsert(*p, e.clone()));
            }
        }
        self.published = rib;
        self.apply(ops)
    }

    fn apply(&mut self, ops: Vec<Mutation<Prefix, Entry>>) -> Result<(), Error> {
        let count = ops.len();
        if count != 0 {
            self.writer.apply_batch(ops)?;
        }
        let version = self.reader.ordered.version()?;
        self.view.send_modify(|v| {
            v.report.rib_version = version;
            v.report.changes += count as u64;
        });
        Ok(())
    }
}
impl Drop for Manager {
    fn drop(&mut self) {
        self.view.send_modify(|v| {
            v.report.sync = Sync::Stopped;
            v.decisions.clear();
        });
        let _ = self.publish(Rib::new());
    }
}

/// Synthetic status source for downstream lifecycle tests only.
#[cfg(feature = "test-support")]
pub mod test_support {
    use super::*;

    pub struct Publisher(watch::Sender<View>);

    pub fn channel() -> (Publisher, Status) {
        let (tx, rx) = watch::channel(View::default());
        (Publisher(tx), Status(rx))
    }

    pub fn signal(tx: &Publisher, sync: Sync, version: u64) {
        tx.0.send_modify(|x| {
            x.report.sync = sync;
            x.report.rib_version = version;
        });
    }
}

pub fn validate_capacity(
    init: &mut nos_platform::config::tables::Startup<'_>,
    registration: &Registration<StaticRouteConfigTable>,
) -> Result<(), ConfigError> {
    let t = init.table(registration)?;
    init.add_validator(move |v| {
        if v.len(&t)? > 16384 {
            Err(ConfigError::Invalid("route limit"))
        } else {
            Ok(())
        }
    });
    Ok(())
}

#[cfg(feature = "cli")]
pub mod cli;
