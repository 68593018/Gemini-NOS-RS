//! One serial writer. The caller owns the runtime, stop signal and task.
mod reconcile;
use nos_model::interface::{Address, InterfaceTable, Interfaces, State};
use nos_platform::{
    config::{Snapshot, Subscription},
    data::{Mutation, Poisoned, ReadHandle, WriteHandle},
    linux::{self, Event, Events, Linux},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};
use tokio::sync::{oneshot, watch};

type Rows = BTreeMap<String, State>;
type Sockets = (Linux, Events);
type Owned = (String, u32, Address);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Application {
    Pending,
    Applied,
    Failed(String),
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SyncState {
    #[default]
    Starting,
    Ready,
    Lost(String),
    Stopped,
}
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub sync: SyncState,
    pub version: Option<u64>,
    pub applications: BTreeMap<String, Application>,
    /// Linux Access mutation calls, including rejected attempts.
    pub writes: u64,
    pub updates: u64,
    pub recoveries: u64,
}

#[derive(Clone)]
pub struct Query {
    reader: ReadHandle<InterfaceTable>,
    status: watch::Receiver<Report>,
}
impl Query {
    /// Check sync and version before using application results. Rows and report
    /// are separate observations. Use the table subscription for changes.
    pub fn report(&self) -> Report {
        let mut r = self.status.borrow().clone();
        if self.status.has_changed().is_err() {
            r.sync = SyncState::Stopped
        }
        r
    }
    pub fn all(&self) -> Result<Vec<State>, Poisoned> {
        let mut v = Vec::new();
        self.reader.with_all(|_, s| v.push(s.clone()))?;
        v.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(v)
    }
    pub fn get(&self, name: &str) -> Result<Option<State>, Poisoned> {
        self.reader.with_entry(&name.to_owned(), |row| row.cloned())
    }
}

#[derive(Debug)]
pub enum Error {
    Linux(linux::Error),
    Table,
    ConfigClosed,
}
impl From<linux::Error> for Error {
    fn from(e: linux::Error) -> Self {
        Self::Linux(e)
    }
}
impl From<Poisoned> for Error {
    fn from(_: Poisoned) -> Self {
        Self::Table
    }
}

pub struct Manager {
    config: Subscription<Interfaces>,
    writer: WriteHandle<InterfaceTable>,
    status: watch::Sender<Report>,
    open: fn() -> linux::Result<Sockets>,
    published: Rows,
    owned: BTreeSet<Owned>,
    // Retained for diagnostics only. Never used to authorize deletion.
    uncertain: BTreeSet<Owned>,
    secondary: BTreeSet<(u32, Address)>,
    failures: BTreeMap<String, String>,
}
impl Manager {
    /// Supply both handles from the same table and a namespace-local socket opener.
    pub fn new(
        config: Subscription<Interfaces>,
        writer: WriteHandle<InterfaceTable>,
        reader: ReadHandle<InterfaceTable>,
        open: fn() -> linux::Result<Sockets>,
    ) -> Result<(Self, Query), Error> {
        let (status, rx) = watch::channel(Report::default());
        let mut published = Rows::new();
        reader.with_all(|name, s| {
            published.insert(name.clone(), s.clone());
        })?;
        Ok((
            Self {
                config,
                writer,
                status,
                open,
                published,
                owned: BTreeSet::new(),
                uncertain: BTreeSet::new(),
                secondary: BTreeSet::new(),
                failures: BTreeMap::new(),
            },
            Query { reader, status: rx },
        ))
    }
    /// Closing the stop sender also stops processing, including during recovery.
    pub async fn run(mut self, stop: oneshot::Receiver<()>) -> Result<(), Error> {
        tokio::select! {
            biased;
            _ = stop => Ok(()),
            result = self.drive() => result,
        }
    }
    async fn drive(&mut self) -> Result<(), Error> {
        let mut running = self.config.next().await.ok_or(Error::ConfigClosed)?;
        let mut sockets = (self.open)()?;
        self.pending(&running);
        // No writes before successful discovery. Initial failure is visible to the caller.
        let rows = self.discover(&mut sockets).await?;
        let mut cycle = self.apply(&mut sockets, &running, rows).await;
        loop {
            match cycle {
                Ok(rows) => self.confirm(&running, rows)?,
                Err(e) => {
                    self.invalidate(e)?;
                    drop(sockets);
                    loop {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        match self.reopen().await {
                            Ok((fresh, rows)) => {
                                sockets = fresh;
                                self.confirm(&running, rows)?;
                                break;
                            }
                            Err(e) => self
                                .status
                                .send_modify(|r| r.sync = SyncState::Lost(e.to_string())),
                        }
                    }
                }
            }
            cycle = loop {
                tokio::select! {
                    revision = self.config.next() => {
                        running = revision.ok_or(Error::ConfigClosed)?;
                        self.pending(&running);
                        break match self.discover(&mut sockets).await {
                            Ok(rows) => self.apply(&mut sockets, &running, rows).await,
                            Err(e) => Err(e),
                        };
                    },
                    event = sockets.1.recv() => match event {
                        Ok(e) => if self.observe(e) {
                            break self.discover(&mut sockets).await;
                        },
                        Err(e) => break Err(e),
                    }
                }
            };
        }
    }
    async fn reopen(&mut self) -> linux::Result<(Sockets, Rows)> {
        let mut fresh = (self.open)()?;
        let rows = self.discover(&mut fresh).await?;
        Ok((fresh, rows))
    }

    fn pending(&mut self, r: &Snapshot<Interfaces>) {
        self.failures.clear();
        self.status.send_modify(|s| {
            s.version = Some(r.version());
            s.applications = r
                .value()
                .0
                .keys()
                .chain(self.owned.iter().map(|(n, _, _)| n))
                .map(|n| (n.clone(), Application::Pending))
                .collect();
        });
    }
    fn invalidate(&mut self, e: linux::Error) -> Result<(), Error> {
        self.status.send_modify(|s| {
            s.sync = SyncState::Lost(e.to_string());
            s.recoveries += 1;
            s.applications
                .values_mut()
                .for_each(|a| *a = Application::Pending);
        });
        self.uncertain.append(&mut self.owned);
        self.publish(Rows::new())
    }
    fn publish(&mut self, rows: Rows) -> Result<(), Error> {
        let mut ops = Vec::new();
        for name in self.published.keys().filter(|k| !rows.contains_key(*k)) {
            ops.push(Mutation::Remove(name.clone()));
        }
        for (name, s) in &rows {
            if self.published.get(name) != Some(s) {
                ops.push(Mutation::Upsert(name.clone(), s.clone()));
            }
        }
        if !ops.is_empty() {
            let count = ops.len();
            self.writer.apply_batch(ops)?;
            self.status.send_modify(|r| r.updates += count as u64);
        }
        self.published = rows;
        Ok(())
    }
}
impl Drop for Manager {
    fn drop(&mut self) {
        self.status.send_modify(|s| s.sync = SyncState::Stopped);
        let _ = self.publish(Rows::new());
    }
}
