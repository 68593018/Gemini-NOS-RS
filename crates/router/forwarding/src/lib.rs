#![cfg(target_os = "linux")]
//! Single-writer IPv4 reconciliation. Managed paths commit on ACK.
mod kernel;
pub use kernel::PROTOCOL;
use kernel::{Snapshot, confirmed, path};
use nos_model_forwarding::{Confirmed, FibTable};
use nos_model_route::{Entry, Prefix, Source};
use nos_platform::{
    data::{
        Mutation, OrderedReader, PatriciaTrie, Poisoned, PrefixReader, SubscriptionUpdate, Tables,
        WriteHandle,
    },
    linux::{self, Events, Linux},
};
use nos_route::{Status, Sync};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroUsize,
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{oneshot, watch},
    time::sleep,
};

#[derive(Clone)]
/// Replace both handles in a single watch update on Route restart.
pub struct Input {
    pub table: nos_route::RibReader,
    pub status: Status,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Application {
    Pending,
    Installed,
    Failed(String),
    Conflict,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Starting,
    Waiting,
    Reconciling,
    Ready,
    Lost(String),
    Stopped,
    Aborted,
}
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub writes: u64,
    pub dumps: u64,
    pub losses: u64,
    pub rejected: u64,
    pub overflows: u64,
    pub events: u64,
    pub passes: u64,
}
#[derive(Clone, Debug, Default)]
/// Ready means the observation pass finished. Check individual outcomes
/// and withdrawal errors before assuming all paths have converged.
pub struct Report {
    pub state: State,
    pub route: Sync,
    pub version: Option<u64>,
    pub stats: Stats,
    pub applications: Arc<BTreeMap<Prefix, Application>>,
    pub withdrawals: Arc<BTreeMap<Prefix, String>>,
    pub remaining: usize,
    pub last_loss: Option<String>,
}
pub type FibWriter = WriteHandle<FibTable, PatriciaTrie<Prefix, Confirmed>>;

/// Both capabilities refer to the same live table. No cursor or snapshot is retained.
#[derive(Clone)]
pub struct FibReader {
    ordered: OrderedReader<FibTable>,
    prefixes: PrefixReader<FibTable>,
}
impl FibReader {
    pub fn ordered(&self) -> &OrderedReader<FibTable> {
        &self.ordered
    }
    /// Live ordered page. Resume strictly after the returned key, even if deleted.
    /// A missing continuation means this read reached the end of the table.
    pub fn page(
        &self,
        after: Option<Prefix>,
        size: usize,
    ) -> Result<(Vec<Confirmed>, Option<Prefix>), &'static str> {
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
            .map_err(|_| "FIB unavailable")?;
        Ok((rows, if page.count > size { last } else { None }))
    }
    pub fn prefixes(&self) -> &PrefixReader<FibTable> {
        &self.prefixes
    }
}

/// The directory is private to this one registration and discarded before startup.
pub fn create_fib() -> (FibWriter, FibReader) {
    let mut tables = Tables::new();
    let writer = tables
        .create_ordered_prefix::<FibTable, _>(PatriciaTrie::default())
        .expect("fresh directory");
    let ordered = tables.require_ordered::<FibTable>();
    let prefixes = tables.require_prefix::<FibTable>();
    let views = tables
        .prepare()
        .expect("both capabilities registered above");
    (
        writer,
        FibReader {
            ordered: views.reader(&ordered).expect("same directory"),
            prefixes: views.reader(&prefixes).expect("same directory"),
        },
    )
}

#[derive(Clone)]
pub struct Query {
    table: FibReader,
    rx: watch::Receiver<Report>,
}
impl Query {
    /// Initial convergence observation only. Report and table are separate reads.
    pub fn confirmed_rows(&self, rib_version: u64) -> Option<usize> {
        let report = self.report();
        let count = report.applications.len();
        (report.state == State::Ready
            && report.version == Some(rib_version)
            && report.withdrawals.is_empty()
            && report
                .applications
                .values()
                .all(|a| *a == Application::Installed)
            && self.table.ordered().len().ok() == Some(count))
        .then_some(count)
    }

    pub fn reader(&self) -> &FibReader {
        &self.table
    }

    pub fn report(&self) -> Report {
        self.rx.borrow().clone()
    }
    pub fn all(&self) -> Result<Vec<Confirmed>, Poisoned> {
        let mut v = vec![];
        self.table.ordered.range(
            (std::ops::Bound::Unbounded, std::ops::Bound::Unbounded),
            NonZeroUsize::MAX,
            |_, e| v.push(e.clone()),
        )?;
        Ok(v)
    }
    pub fn get(&self, p: Prefix) -> Result<Option<Confirmed>, Poisoned> {
        self.table.ordered.with_entry(&p, |e| e.cloned())
    }
    pub fn application(&self, p: Prefix) -> Option<Application> {
        self.rx.borrow().applications.get(&p).cloned()
    }
    /// Desired paths without a confirmed installation. See Report::withdrawals
    /// for errors removing paths no longer desired.
    pub fn differences(&self) -> BTreeMap<Prefix, Application> {
        self.report()
            .applications
            .iter()
            .filter(|(_, a)| **a != Application::Installed)
            .map(|(p, a)| (*p, a.clone()))
            .collect()
    }
}
#[derive(Debug)]
pub enum Error {
    Table,
    Linux(linux::Error),
    Cleanup,
}
impl From<Poisoned> for Error {
    fn from(_: Poisoned) -> Self {
        Self::Table
    }
}
impl From<linux::Error> for Error {
    fn from(e: linux::Error) -> Self {
        Self::Linux(e)
    }
}
type Open = fn() -> linux::Result<(Linux, Events)>;
pub struct Manager {
    inputs: watch::Receiver<Input>,
    capacity: NonZeroUsize,
    writer: FibWriter,
    open: Open,
    tx: watch::Sender<Report>,
    report: Report,
    fib: FibReader,
    retry: BTreeSet<Prefix>,
    // Only populated during loss/shutdown, while the live FIB is invalid.
    recovery: Vec<Confirmed>,
    uncertain: Option<Entry>,
}
impl Manager {
    /// Prepare a fresh FIB. Kernel access begins in run.
    pub fn prepare(inputs: watch::Receiver<Input>, open: Open) -> Result<(Self, Query), Error> {
        let (writer, reader) = create_fib();
        Self::new(
            inputs,
            NonZeroUsize::new(256).unwrap(),
            writer,
            reader,
            open,
        )
    }

    pub fn new(
        inputs: watch::Receiver<Input>,
        capacity: NonZeroUsize,
        writer: FibWriter,
        table: FibReader,
        open: Open,
    ) -> Result<(Self, Query), Error> {
        let (tx, rx) = watch::channel(Report::default());
        let mut stale = vec![];
        table
            .ordered
            .with_all(|p, _| stale.push(Mutation::Remove(*p)))?;
        let mut m = Self {
            inputs,
            capacity,
            writer,
            open,
            tx,
            report: Report::default(),
            fib: table.clone(),
            retry: BTreeSet::new(),
            recovery: vec![],
            uncertain: None,
        };
        m.publish(stale)?;
        Ok((m, Query { table, rx }))
    }
    fn publish(&mut self, ops: Vec<Mutation<Prefix, Confirmed>>) -> Result<(), Error> {
        if !ops.is_empty() {
            self.writer.apply_batch(ops)?;
        }
        Ok(())
    }
    fn notify(&mut self, state: State) {
        self.report.state = state;
        self.tx.send_modify(|r| {
            let apps = std::mem::take(&mut r.applications);
            *r = self.report.clone();
            r.applications = apps;
        });
    }
    pub async fn run(mut self, mut stop: oneshot::Receiver<()>) -> Result<(), Error> {
        let mut delay = 100;
        loop {
            let passes = self.report.stats.passes;
            match self.drive(&mut stop).await {
                Err(Error::Linux(e)) => {
                    self.report.stats.losses += 1;
                    self.report.last_loss = Some(e.to_string());
                    if self.report.stats.passes != passes {
                        delay = 0;
                    }
                    self.invalidate()?;
                    self.notify(State::Lost(e.to_string()));
                    tokio::select! {_= &mut stop=>break,_=sleep(Duration::from_millis(delay))=>{}}
                    delay = (delay * 2).clamp(100, 2000);
                }
                Ok(()) => break,
                Err(e) => return Err(e),
            }
        }
        self.invalidate()?;
        let result = self.cleanup().await;
        if let Err(ref e) = result {
            self.notify(State::Lost(format!("cleanup: {e:?}")))
        } else {
            self.notify(State::Stopped)
        }
        result
    }
    fn invalidate(&mut self) -> Result<(), Error> {
        self.report.version = None;
        self.tx.send_modify(|r| r.applications = Arc::default());
        let mut ops = vec![];
        self.fib.ordered.with_all(|p, c| {
            if c.path.source == Source::Static {
                self.recovery.push(c.clone());
            }
            ops.push(Mutation::Remove(*p));
        })?;
        self.publish(ops)
    }

    // A dump can validate an earlier ACK or an in-flight request. Never
    // infer ownership of unrelated rows (including identical startup rows).
    fn verify(&mut self, s: &Snapshot) {
        self.recovery.retain(|c| s.matches(&c.path));
        if let Some(e) = self.uncertain.take().filter(|e| s.matches(e)) {
            self.recovery
                .retain(|c| c.path.destination != e.destination);
            self.recovery.push(confirmed(e));
        }
        self.report.remaining = self.recovery.len();
    }

    async fn cleanup(&mut self) -> Result<(), Error> {
        if self.recovery.is_empty() && self.uncertain.is_none() {
            return Ok(());
        }
        let (mut l, _events) = (self.open)()?;
        let snapshot = Snapshot::read(&mut l, &mut self.report.stats).await?;
        self.verify(&snapshot);
        let mut failed = BTreeMap::new();
        for c in &self.recovery {
            self.report.stats.writes += 1;
            if let Err(e) = l.delete_gateway_path(&path(&c.path)).await {
                failed.insert(c.path.destination, e.to_string());
            }
        }
        self.report.withdrawals = Arc::new(failed);
        let snapshot = Snapshot::read(&mut l, &mut self.report.stats).await?;
        self.verify(&snapshot);
        if !self.recovery.is_empty() {
            return Err(Error::Cleanup);
        }
        Ok(())
    }

    fn event(&mut self, event: linux::Event, dirty: &mut Dirty) -> Result<(), Error> {
        self.report.stats.events += 1;
        let deleted = matches!(event, linux::Event::RouteDeleted(_));
        let r = match event {
            linux::Event::RouteDeleted(r) | linux::Event::RouteUpsert(r) if r.table == 254 => r,
            _ => return Ok(()),
        };
        let p =
            Prefix::new(r.destination.ip, r.destination.length()).map_err(linux::Error::Invalid)?;
        if r.metric == Some(4242) {
            let managed = self.fib.ordered.with_entry(&p, |c| {
                c.filter(|c| c.path.source == Source::Static)
                    .map(|c| path(&c.path))
            })?;
            if managed.is_some_and(|old| if deleted { old == r } else { old != r }) {
                return Err(linux::Error::Resync(format!("managed path changed {p:?}")).into());
            }
            if deleted && self.retry.contains(&p) {
                dirty.keys.insert(p);
            }
        }
        if r.protocol == 2 && r.gateway.is_none() {
            dirty.connected.insert(p);
            dirty.keys.insert(p);
        }
        Ok(())
    }

    async fn drive(&mut self, stop: &mut oneshot::Receiver<()>) -> Result<(), Error> {
        let (mut l, mut events) = (self.open)()?;
        let initial = Snapshot::read(&mut l, &mut self.report.stats).await?;
        self.verify(&initial);
        drop(initial);
        let restored = self
            .recovery
            .drain(..)
            .map(|c| Mutation::Upsert(c.path.destination, c))
            .collect();
        self.publish(restored)?;
        let mut replace = true;
        let mut retry_at = tokio::time::Instant::now() + Duration::from_secs(2);
        loop {
            let mut input = self.inputs.borrow_and_update().clone();
            let mut sub = input.table.ordered().subscribe(self.capacity)?;
            let mut closed = false;
            let mut dirty = Dirty::default();
            let mut version = sub.resync(|p, _| {
                dirty.keys.insert(*p);
            })?;
            self.full(&mut dirty)?;
            let mut withdrawn = false;
            loop {
                if stop.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
                    return Ok(());
                }
                if matches!(self.inputs.has_changed(), Ok(true)) {
                    break;
                }
                let report = input.status.snapshot();
                closed |= input.status.closed();
                let sync = if closed { Sync::Stopped } else { report.sync };
                self.report.route = sync.clone();
                let ready = sync == Sync::Ready;
                let hold = matches!(sync, Sync::Computing | Sync::Starting);
                if ready && withdrawn {
                    version = sub.resync(|p, _| {
                        dirty.keys.insert(*p);
                    })?;
                    self.full(&mut dirty)?;
                    withdrawn = false;
                }
                let binding = self.inputs.clone();
                let valid = || {
                    !matches!(binding.has_changed(), Ok(true))
                        && (closed
                            || (!input.status.closed()
                                && input.status.current().sync == sync
                                && (!ready
                                    || (version == input.status.current().rib_version
                                        && input.table.ordered().version() == Ok(version)))))
                };
                self.report.version = None;
                if !hold && valid() {
                    if !ready && !withdrawn {
                        self.full(&mut dirty)?;
                        withdrawn = true;
                    }
                    self.report.version = ready.then_some(version);
                    if !dirty.keys.is_empty() {
                        self.notify(State::Reconciling);
                        let mut snapshot = None;
                        while !dirty.keys.is_empty() {
                            if stop.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
                                return Ok(());
                            }
                            if !valid() {
                                break;
                            }
                            self.chunk(
                                &mut l,
                                ready.then_some(&input.table),
                                &mut dirty,
                                &mut snapshot,
                            )
                            .await?;
                            // Bound multicast backlog during long serial ACK runs.
                            for _ in 0..128 {
                                tokio::select! {biased;
                                    event=events.recv()=>{self.event(event?,&mut dirty)?;if !dirty.connected.is_empty(){snapshot=None;}},
                                    _=std::future::ready(())=>break
                                }
                            }
                        }
                        if !dirty.keys.is_empty() {
                            continue;
                        }
                        self.report.stats.passes += 1;
                    }
                    if !valid() {
                        continue;
                    }
                    self.notify(if ready { State::Ready } else { State::Waiting });
                } else {
                    self.notify(State::Waiting);
                }
                tokio::select! {
                    biased;
                    _=&mut *stop=>return Ok(()),
                    r=self.inputs.changed(),if replace=>{if r.is_ok(){break}replace=false;}
                    change=sub.next(),if !closed=>match change?{
                        SubscriptionUpdate::Closed=>closed=true,
                        SubscriptionUpdate::ResyncRequired=>{
                            self.report.stats.overflows+=1;
                            version=sub.resync(|p,_|{dirty.keys.insert(*p);})?;
                            self.full(&mut dirty)?;
                        }
                        SubscriptionUpdate::Changes{keys,version:v}=>{version=v;dirty.keys.extend(keys);}
                    },
                    live=input.status.changed(),if !closed=>closed = !live,
                    event=events.recv()=>self.event(event?,&mut dirty)?,
                    _ = tokio::time::sleep_until(retry_at), if !self.retry.is_empty() => {
                        dirty.keys.extend(&self.retry);
                        retry_at=tokio::time::Instant::now()+Duration::from_secs(2);
                    },
                }
            }
        }
    }

    fn full(&self, d: &mut Dirty) -> Result<(), Error> {
        self.fib.ordered.with_all(|p, _| {
            d.keys.insert(*p);
        })?;
        d.keys.extend(&self.retry);
        d.keys.extend(self.tx.borrow().applications.keys());
        Ok(())
    }
    async fn chunk(
        &mut self,
        l: &mut Linux,
        rib: Option<&nos_route::RibReader>,
        dirty: &mut Dirty,
        snapshot: &mut Option<Snapshot>,
    ) -> Result<(), Error> {
        let mut ops = vec![];
        let mut outcomes = vec![];
        let mut loss = None;
        for _ in 0..64 {
            let Some(p) = dirty.keys.pop_first() else {
                break;
            };
            let refresh = dirty.connected.remove(&p);
            let desired = match rib {
                Some(r) => r.ordered().with_entry(&p, |e| e.cloned())?,
                None => None,
            };
            let old = self.fib.ordered.with_entry(&p, |c| c.cloned())?;
            let op = operation(desired.as_ref(), old.as_ref());
            let connected = desired
                .as_ref()
                .is_some_and(|e| e.source == Source::Connected);
            let mut next = old.clone();
            let mut result = desired.as_ref().map(|_| Application::Installed);
            self.retry.remove(&p);
            Arc::make_mut(&mut self.report.withdrawals).remove(&p);
            if let Some(op) = op {
                self.report.stats.writes += 1;
                #[cfg(test)]
                let injected = lifecycle::FAULT.take();
                #[cfg(test)]
                let reply = match injected {
                    Some(lifecycle::Fault::Reject) => Err(linux::Error::Permission(1)),
                    Some(lifecycle::Fault::LoseAck) => op
                        .send(l)
                        .await
                        .and(Err(linux::Error::Resync("injected ACK loss".into()))),
                    None => op.send(l).await,
                };
                #[cfg(not(test))]
                let reply = op.send(l).await;
                match reply {
                    Ok(()) => {
                        match op {
                            Operation::Add(_) => self.report.remaining += 1,
                            Operation::Delete(_) => self.report.remaining -= 1,
                            Operation::Replace(_) => {}
                        }
                        next = desired
                            .clone()
                            .filter(|e| e.source == Source::Static)
                            .map(confirmed);
                    }
                    Err(e) if unknown(&e) => {
                        if !matches!(op, Operation::Delete(_)) {
                            self.uncertain = desired;
                        }
                        loss = Some(e);
                        break;
                    }
                    Err(e) => {
                        self.report.stats.rejected += 1;
                        if matches!(e, linux::Error::NotFound(_))
                            && !matches!(op, Operation::Add(_))
                        {
                            loss = Some(linux::Error::Resync(format!("old path missing: {e}")));
                            break;
                        }
                        self.retry.insert(p);
                        if matches!(op, Operation::Delete(_)) {
                            Arc::make_mut(&mut self.report.withdrawals).insert(p, e.to_string());
                        }
                        result = desired.as_ref().map(|_| {
                            if matches!(e, linux::Error::Exists(_)) {
                                Application::Conflict
                            } else {
                                Application::Failed(e.to_string())
                            }
                        });
                        if old
                            .as_ref()
                            .is_some_and(|c| c.path.source == Source::Connected)
                        {
                            next = None;
                        }
                    }
                }
            } else if desired.is_none() {
                next = None;
            }
            if connected
                && !self.retry.contains(&p)
                && (refresh || next.as_ref().map(|c| &c.path) != desired.as_ref())
            {
                if snapshot.is_none() {
                    match Snapshot::read(l, &mut self.report.stats).await {
                        Ok(s) => *snapshot = Some(s),
                        Err(e) => {
                            loss = Some(e);
                            if next != old {
                                ops.push(Mutation::Remove(p));
                            }
                            break;
                        }
                    }
                }
                next = match snapshot
                    .as_ref()
                    .unwrap()
                    .connected(desired.as_ref().unwrap())
                {
                    Ok(c) => Some(c),
                    Err(a) => {
                        result = Some(a);
                        None
                    }
                };
            }
            if next != old {
                ops.push(match next {
                    Some(c) => Mutation::Upsert(p, c),
                    None => Mutation::Remove(p),
                });
            }
            outcomes.push((p, result));
        }
        self.publish(ops)?;
        self.tx.send_modify(|r| {
            let apps = Arc::make_mut(&mut r.applications);
            for (p, result) in outcomes {
                match result {
                    Some(a) => {
                        apps.insert(p, a);
                    }
                    None => {
                        apps.remove(&p);
                    }
                }
            }
        });
        if let Some(e) = loss {
            return Err(e.into());
        }
        Ok(())
    }
}
#[derive(Default)]
struct Dirty {
    keys: BTreeSet<Prefix>,
    connected: BTreeSet<Prefix>,
}

fn unknown(e: &linux::Error) -> bool {
    matches!(
        e,
        linux::Error::Connection(_)
            | linux::Error::Parse(_)
            | linux::Error::Io(_)
            | linux::Error::Resync(_)
    )
}
#[derive(Debug, PartialEq)]
enum Operation {
    Add(linux::Route),
    Replace(linux::Route),
    Delete(linux::Route),
}
fn operation(desired: Option<&Entry>, old: Option<&Confirmed>) -> Option<Operation> {
    let current = old.map(|c| &c.path).filter(|e| e.source == Source::Static);
    match (desired.filter(|e| e.source == Source::Static), current) {
        (Some(e), None) => Some(Operation::Add(path(e))),
        (None, Some(e)) => Some(Operation::Delete(path(e))),
        (Some(e), Some(o)) if e != o => Some(Operation::Replace(path(e))),
        _ => None,
    }
}
impl Operation {
    async fn send(&self, l: &mut Linux) -> linux::Result<()> {
        match self {
            Self::Add(r) => l.add_route(r).await,
            Self::Delete(r) => l.delete_gateway_path(r).await,
            Self::Replace(r) => l.replace_gateway_path(r).await,
        }
    }
}
impl Drop for Manager {
    fn drop(&mut self) {
        if !matches!(self.report.state, State::Stopped | State::Lost(_)) {
            let _ = self.invalidate();
            self.notify(State::Aborted)
        }
    }
}

#[cfg(test)]
mod lifecycle;

#[cfg(feature = "cli")]
pub mod cli;
