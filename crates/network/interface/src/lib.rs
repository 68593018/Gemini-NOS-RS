#![cfg(target_os = "linux")]
//! One serial writer. The caller owns the runtime, stop signal and task.
mod reconcile;
use nos_model_interface::{Address, InterfaceConfigTable, InterfaceTable, Interfaces, State};
use nos_platform::{
    config::tables::{ConfigError, ConfigSubscription, ConfigTable, ConfigTables, Registration},
    data::{Mutation, Poisoned, ReadHandle, SubscriptionUpdate, Table, WriteHandle, share_table},
    linux::{self, Event, Events, Linux},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};
use tokio::sync::{oneshot, watch};

type Keys = BTreeSet<String>;
type Rows = BTreeMap<String, State>;
type Sockets = (Linux, Events);
type Owned = (String, u32, Address);

pub use nos_model_interface::status::{Application, Report, SyncState};

#[derive(Clone)]
pub struct Query {
    reader: ReadHandle<InterfaceTable>,
    status: watch::Receiver<Report>,
}
impl Query {
    pub fn reader(&self) -> &ReadHandle<InterfaceTable> {
        &self.reader
    }

    /// Latest-state notifications. A closed sender means Stopped.
    pub fn subscribe(&self) -> watch::Receiver<Report> {
        self.status.clone()
    }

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
    Subscription(ConfigError),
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

pub fn register_config(
    b: &mut ConfigTables,
) -> Result<Registration<InterfaceConfigTable>, ConfigError> {
    b.register_persistent::<InterfaceConfigTable, _>(BTreeMap::new(), |k, v| {
        InterfaceConfigTable::check(k, v)
    })
}

#[derive(Default)]
struct Intent {
    version: u64,
    ports: Interfaces,
}
impl Intent {
    async fn refresh(
        &mut self,
        sub: &mut ConfigSubscription<InterfaceConfigTable>,
    ) -> Result<Keys, Error> {
        let mut changed = Keys::new();
        match sub
            .next_with(|k, v| match v {
                Some(s) => {
                    self.ports.0.insert(k.clone(), s.clone());
                }
                None => {
                    self.ports.0.remove(k);
                }
            })
            .await
            .map_err(|_| Error::ConfigClosed)?
        {
            SubscriptionUpdate::Closed => return Err(Error::ConfigClosed),
            SubscriptionUpdate::Changes { version, keys } => {
                self.version = version;
                changed.extend(keys)
            }
            SubscriptionUpdate::ResyncRequired => {
                changed.extend(self.ports.0.keys().cloned());
                self.ports.0.clear();
                self.version = sub
                    .resync(|k, s| {
                        changed.insert(k.clone());
                        self.ports.0.insert(k.clone(), s.clone());
                        Ok(())
                    })
                    .map_err(|_| Error::ConfigClosed)?;
            }
        }
        Ok(changed)
    }
}

pub struct Manager {
    config: ConfigSubscription<InterfaceConfigTable>,
    writer: WriteHandle<InterfaceTable>,
    status: watch::Sender<Report>,
    open: fn() -> linux::Result<Sockets>,
    reader: ReadHandle<InterfaceTable>,
    observed: Rows,
    names: BTreeMap<u32, String>,
    dirty: Keys,
    retry: Keys,
    owned: BTreeSet<Owned>,
    // Retained for diagnostics only. Never used to authorize deletion.
    uncertain: BTreeSet<Owned>,
    secondary: BTreeSet<(u32, Address)>,
    failures: BTreeMap<String, String>,
}
impl Manager {
    /// Prepare a fresh instance before spawning the writer task.
    pub fn prepare(
        config: &ConfigTable<InterfaceConfigTable>,
        open: fn() -> linux::Result<Sockets>,
    ) -> Result<(Self, Query), Error> {
        let subscription = config
            .subscribe(256.try_into().unwrap())
            .map_err(Error::Subscription)?;
        let (writer, reader) = share_table(Table::<InterfaceTable>::new());
        Self::new(subscription, writer, reader, open)
    }

    /// Supply both handles from the same table and a namespace-local socket opener.
    pub fn new(
        config: ConfigSubscription<InterfaceConfigTable>,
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
                dirty: published.keys().cloned().collect(),
                observed: published,
                names: BTreeMap::new(),
                retry: Keys::new(),
                reader: reader.clone(),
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
        let mut running = Intent::default();
        running.refresh(&mut self.config).await?;
        let mut sockets = self.open_interfaces()?;
        // Initial discovery failures are visible to the caller.
        self.pending(&running, &running.ports.0.keys().cloned().collect());
        self.discover(&mut sockets).await?;
        loop {
            match self.process(&mut sockets, &mut running).await {
                Err(Error::Linux(e)) => self.invalidate(e)?,
                result => return result,
            }
            drop(sockets);
            loop {
                tokio::time::sleep(Duration::from_millis(100)).await;
                match self.reopen().await {
                    Ok(fresh) => {
                        sockets = fresh;
                        break;
                    }
                    Err(e) => self
                        .status
                        .send_modify(|r| r.sync = SyncState::Lost(e.to_string())),
                }
            }
            // A commit may have arrived while the socket was unavailable.
            tokio::select! {
                biased;
                revision=running.refresh(&mut self.config)=>{revision?;}
                _=std::future::ready(())=>{}
            }
        }
    }
    fn open_interfaces(&self) -> linux::Result<Sockets> {
        let mut pair = (self.open)()?;
        pair.1.interfaces_only()?;
        Ok(pair)
    }
    async fn reopen(&mut self) -> linux::Result<Sockets> {
        let mut fresh = self.open_interfaces()?;
        self.discover(&mut fresh).await?;
        Ok(fresh)
    }
    async fn process(&mut self, sockets: &mut Sockets, r: &mut Intent) -> Result<(), Error> {
        let mut keys: Keys = r
            .ports
            .0
            .keys()
            .chain(self.status.borrow().applications.keys())
            .cloned()
            .collect();
        let mut deadline = tokio::time::Instant::now() + Duration::from_millis(500);
        loop {
            self.drain(&mut sockets.1)?;
            if !keys.is_empty() {
                self.pending(r, &keys);
                for name in &keys {
                    self.apply(sockets, r, name).await?;
                }
            }
            if self.status.borrow().sync != SyncState::Ready {
                // Allow cancellation between initial writes and publication.
                tokio::task::yield_now().await;
                self.drain(&mut sockets.1)?;
            }
            keys.append(&mut self.dirty);
            self.confirm(r, keys)?;
            keys = tokio::select! {
                revision=r.refresh(&mut self.config)=>revision?,
                _=tokio::time::sleep_until(deadline), if !self.retry.is_empty()=>{
                    deadline=tokio::time::Instant::now()+Duration::from_millis(500);
                    std::mem::take(&mut self.retry)
                }
                event=sockets.1.recv()=>{self.observe(event?)?;Keys::new()}
            };
            if self.retry.is_empty() {
                deadline = tokio::time::Instant::now() + Duration::from_millis(500);
            }
        }
    }
    fn pending(&mut self, r: &Intent, keys: &Keys) {
        self.status.send_modify(|s| {
            s.version = Some(r.version);
            for n in keys {
                self.failures.remove(n);
                s.applications.insert(n.clone(), Application::Pending);
            }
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
        self.clear()
    }
    fn clear(&mut self) -> Result<(), Error> {
        self.dirty
            .extend(std::mem::take(&mut self.observed).into_keys());
        self.names.clear();
        self.retry.clear();
        let keys = std::mem::take(&mut self.dirty);
        self.publish(&keys)
    }
    fn publish(&mut self, keys: &Keys) -> Result<(), Error> {
        let mut ops = Vec::new();
        for name in keys {
            let row = self.observed.get(name);
            if self.reader.with_entry(name, |old| old != row)? {
                ops.push(match row {
                    Some(s) => Mutation::Upsert(name.clone(), s.clone()),
                    None => Mutation::Remove(name.clone()),
                });
            }
        }
        if !ops.is_empty() {
            let count = ops.len();
            self.writer.apply_batch(ops)?;
            self.status.send_modify(|r| r.updates += count as u64);
        }
        Ok(())
    }
}
impl Drop for Manager {
    fn drop(&mut self) {
        self.status.send_modify(|s| s.sync = SyncState::Stopped);
        let _ = self.clear();
    }
}

pub fn validate_capacity(
    init: &mut nos_platform::config::tables::Startup<'_>,
    registration: &Registration<InterfaceConfigTable>,
) -> Result<(), ConfigError> {
    let t = init.table(registration)?;
    init.add_validator(move |v| {
        if v.len(&t)? > 1024 {
            Err(ConfigError::Invalid("interface limit"))
        } else {
            Ok(())
        }
    });
    Ok(())
}

#[cfg(feature = "cli")]
pub mod cli;
