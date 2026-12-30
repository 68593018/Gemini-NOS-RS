#![cfg(target_os = "linux")]
//! Single-writer IPv4 reconciliation. Notifications invalidate snapshots.
mod kernel;
pub use kernel::PROTOCOL;
use kernel::{Owned, Snapshot, path};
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
use std::{collections::BTreeMap, num::NonZeroUsize, sync::Arc, time::Duration};
use tokio::{
    sync::{oneshot, watch},
    time::{sleep, timeout},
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
type Fib = BTreeMap<Prefix, Confirmed>;
type Rib = BTreeMap<Prefix, Entry>;
type Open = fn() -> linux::Result<(Linux, Events)>;
pub struct Manager {
    inputs: watch::Receiver<Input>,
    capacity: NonZeroUsize,
    writer: FibWriter,
    open: Open,
    tx: watch::Sender<Report>,
    report: Report,
    published: Fib,
    owned: Owned,
}
impl Manager {
    pub fn new(
        inputs: watch::Receiver<Input>,
        capacity: NonZeroUsize,
        writer: FibWriter,
        table: FibReader,
        open: Open,
    ) -> Result<(Self, Query), Error> {
        let (tx, rx) = watch::channel(Report::default());
        let mut published = Fib::new();
        table.ordered.with_all(|p, e| {
            published.insert(*p, e.clone());
        })?;
        let mut m = Self {
            inputs,
            capacity,
            writer,
            open,
            tx,
            report: Report::default(),
            published,
            owned: Owned::new(),
        };
        m.publish(Fib::new())?;
        Ok((m, Query { table, rx }))
    }
    fn publish(&mut self, fib: Fib) -> Result<(), Error> {
        let mut ops = vec![];
        for p in self.published.keys().filter(|p| !fib.contains_key(*p)) {
            ops.push(Mutation::Remove(*p))
        }
        for (p, e) in &fib {
            if self.published.get(p) != Some(e) {
                ops.push(Mutation::Upsert(*p, e.clone()))
            }
        }
        if !ops.is_empty() {
            self.writer.apply_batch(ops)?;
        }
        self.published = fib;
        Ok(())
    }
    fn notify(&mut self, state: State) {
        self.report.state = state;
        self.report.remaining = self.owned.len();
        self.tx.send_replace(self.report.clone());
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
                        delay = 100;
                    }
                    self.invalidate()?;
                    self.notify(State::Lost(e.to_string()));
                    tokio::select! {_= &mut stop=>break,_=sleep(Duration::from_millis(delay))=>{}}
                    delay = (delay * 2).min(2000);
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
        self.report.applications = Arc::default();
        self.report.version = None;
        self.publish(Fib::new())
    }
    async fn cleanup(&mut self) -> Result<(), Error> {
        if self.owned.is_empty() {
            return Ok(());
        }
        let (mut l, _events) = (self.open)()?;
        Snapshot::read(&mut l, &mut self.report.stats)
            .await?
            .retain(&mut self.owned);
        let mut failed = BTreeMap::new();
        for (p, (r, _)) in &self.owned {
            self.report.stats.writes += 1;
            if let Err(e) = l.delete_gateway_path(r).await {
                failed.insert(*p, e.to_string());
            }
        }
        self.report.withdrawals = Arc::new(failed);
        Snapshot::read(&mut l, &mut self.report.stats)
            .await?
            .retain(&mut self.owned);
        if !self.owned.is_empty() {
            return Err(Error::Cleanup);
        }
        Ok(())
    }
    async fn drive(&mut self, stop: &mut oneshot::Receiver<()>) -> Result<(), Error> {
        let (mut l, mut events) = (self.open)()?;
        let mut replace = true;
        loop {
            let mut input = self.inputs.borrow_and_update().clone();
            let mut sub = input.table.ordered().subscribe(self.capacity)?;
            let mut closed = false;
            loop {
                if stop.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
                    return Ok(());
                }
                let report = input.status.snapshot();
                closed |= input.status.closed();
                let sync = if closed { Sync::Stopped } else { report.sync };
                self.report.route = sync.clone();
                let mut rib = Rib::new();
                let version = sub.resync(|p, e| {
                    rib.insert(*p, e.clone());
                })?;
                let ready = sync == Sync::Ready;
                if !ready {
                    rib.clear();
                }
                if ready && version != report.rib_version {
                    self.report.version = None;
                    self.notify(State::Waiting);
                } else {
                    let hold = matches!(sync, Sync::Computing | Sync::Starting);
                    let binding = self.inputs.clone();
                    let valid = || {
                        if matches!(binding.has_changed(), Ok(true)) {
                            return false;
                        }
                        if closed {
                            return true;
                        }
                        let now = input.status.current();
                        !input.status.closed()
                            && now.sync == sync
                            && (!ready
                                || (now.rib_version == version
                                    && input.table.ordered().version() == Ok(version)))
                    };
                    self.report.version = ready.then_some(version);
                    self.notify(State::Reconciling);
                    if !self.reconcile(&mut l, &rib, hold, valid, stop).await? {
                        if stop.is_terminated() {
                            return Ok(());
                        }
                        if matches!(self.inputs.has_changed(), Ok(true)) {
                            break;
                        }
                        continue;
                    }
                    self.notify(if ready { State::Ready } else { State::Waiting });
                }
                tokio::select! {
                    biased;
                    _ = &mut *stop => return Ok(()),
                    r = self.inputs.changed(), if replace => {
                        if r.is_ok() { break }
                        replace = false;
                    }
                    change = sub.next(), if !closed => match change? {
                        SubscriptionUpdate::Closed => closed = true,
                        SubscriptionUpdate::ResyncRequired => self.report.stats.overflows += 1,
                        SubscriptionUpdate::Changes { .. } => {}
                    },
                    live = input.status.changed(), if !closed => closed = !live,
                    e = events.recv() => {
                        e?;
                        self.report.stats.events += 1;
                        // Drain bursts, including echoes of our own changes.
                        let drain = async {
                            loop {
                                match events.recv().await {
                                    Ok(_) => self.report.stats.events += 1,
                                    Err(e) => break e,
                                }
                            }
                        };
                        if let Ok(err) = timeout(Duration::from_millis(3), drain).await {
                            return Err(err.into());
                        }
                    }
                    _ = sleep(Duration::from_secs(2)) => {}
                }
            }
        }
    }
    async fn reconcile(
        &mut self,
        l: &mut Linux,
        rib: &Rib,
        hold: bool,
        valid: impl Fn() -> bool,
        stop: &mut oneshot::Receiver<()>,
    ) -> Result<bool, Error> {
        let mut s = Snapshot::read(l, &mut self.report.stats).await?;
        s.retain(&mut self.owned);
        let mut live = self.published.clone();
        live.retain(|_, c| s.confirm(&c.path, &self.owned).is_ok());
        self.publish(live)?;
        if !valid() {
            return Ok(false);
        }
        if hold {
            Arc::make_mut(&mut self.report.applications)
                .retain(|p, _| self.published.contains_key(p));
            return Ok(true);
        }
        let mut applications = BTreeMap::new();
        let mut withdrawn = BTreeMap::new();
        let before = self.report.stats.writes;
        for (p, e) in rib {
            applications.insert(
                *p,
                if self.published.get(p).is_some_and(|c| c.path == *e) {
                    Application::Installed
                } else {
                    Application::Pending
                },
            );
        }
        self.report.applications = Arc::new(applications.clone());
        self.notify(State::Reconciling);
        // REPLACE cannot compare the old owner. Use exact delete + EXCL in a
        // namespace shared with other writers, accepting a short forwarding gap.
        for (p, (old, _)) in self.owned.clone() {
            if rib.get(&p).is_some_and(|e| {
                e.source == Source::Static && path(e) == old && !s.foreign(&p, &self.owned)
            }) {
                continue;
            }
            if !valid() || stop.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
                return Ok(false);
            }
            self.report.stats.writes += 1;
            match l.delete_gateway_path(&old).await {
                Ok(()) => {
                    self.owned.remove(&p);
                    if self.published.remove(&p).is_some() {
                        self.writer.remove(&p)?;
                    }
                    if let Some(rows) = s.rows.get_mut(&p) {
                        rows.retain(|r| r != &old)
                    }
                }
                Err(e) => {
                    self.report.stats.rejected += 1;
                    withdrawn.insert(p, e.to_string());
                }
            }
        }
        for (p, e) in rib {
            if e.source != Source::Static
                || self.owned.contains_key(p)
                || !s.active(e)
                || s.foreign(p, &self.owned)
            {
                continue;
            }
            if !valid() || stop.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
                return Ok(false);
            }
            let r = path(e);
            self.report.stats.writes += 1;
            match l.add_route(&r).await {
                Ok(()) => {
                    self.owned.insert(*p, (r, e.next_hop.interface.clone()));
                }
                Err(err) => {
                    self.report.stats.rejected += 1;
                    applications.insert(*p, Application::Failed(err.to_string()));
                }
            }
        }
        if before != self.report.stats.writes {
            s = Snapshot::read(l, &mut self.report.stats).await?;
            s.retain(&mut self.owned);
        }
        if !valid() {
            return Ok(false);
        }
        let mut fib = Fib::new();
        for (p, e) in rib {
            match s.confirm(e, &self.owned) {
                Ok(c) => {
                    fib.insert(*p, c);
                    applications.insert(*p, Application::Installed);
                }
                Err(a) => {
                    if a == Application::Conflict
                        || !matches!(applications[p], Application::Failed(_))
                    {
                        applications.insert(*p, a);
                    }
                }
            }
        }
        self.publish(fib)?;
        self.report.applications = Arc::new(applications);
        self.report.withdrawals = Arc::new(withdrawn);
        self.report.stats.passes += 1;
        Ok(true)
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
