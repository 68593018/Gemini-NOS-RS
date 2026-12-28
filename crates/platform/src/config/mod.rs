//! Typed configuration. Commits publish desired state without waiting for business logic.
mod persistence;

pub use persistence::StartupError;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

/// Implement on value-like models. Shared references must be immutable and
/// clones independently editable. Validation must be read-only and deterministic.
pub trait Validate {
    type Error;
    fn validate(&self) -> Result<(), Self::Error>;
}

/// A complete running revision. Readers share this object through Arc.
#[derive(Debug)]
pub struct Snapshot<C> {
    owner: Arc<()>,
    version: u64,
    value: C,
}

impl<C> Snapshot<C> {
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Only shared access is available, including on an old revision.
    ///
    /// ```compile_fail
    /// use nos_platform::config::Snapshot;
    /// fn change(snapshot: &Snapshot<Vec<u32>>) {
    ///     snapshot.value().push(1);
    /// }
    /// ```
    pub fn value(&self) -> &C {
        &self.value
    }
}

/// An independently editable candidate. Drop to cancel. Commit consumes it.
pub struct Transaction<C> {
    base: Arc<Snapshot<C>>,
    candidate: C,
}

impl<C> Transaction<C> {
    pub fn base_version(&self) -> u64 {
        self.base.version
    }

    /// Edits affect only the candidate. Commit consumes the transaction.
    ///
    /// ```compile_fail,E0382
    /// use nos_platform::config::{Config, Validate};
    /// fn twice<C: Validate + Clone>(center: &Config<C>) {
    ///     let tx = center.begin();
    ///     let _ = center.commit(tx);
    ///     let _ = center.commit(tx);
    /// }
    /// ```
    pub fn edit(&mut self) -> &mut C {
        &mut self.candidate
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CommitError<E> {
    Invalid(E),
    Conflict,
    ForeignCenter,
    VersionExhausted,
}

/// The watch value is the sole running state. Share the center via Arc.
pub struct Config<C> {
    running: watch::Sender<Arc<Snapshot<C>>>,
    saves: Mutex<()>,
}

impl<C: Validate> Config<C> {
    /// Validates the initial revision (version zero).
    pub fn new(value: C) -> Result<Self, C::Error> {
        Self::at_version(value, 0)
    }

    fn at_version(value: C, version: u64) -> Result<Self, C::Error> {
        value.validate()?;
        let (running, _) = watch::channel(Arc::new(Snapshot {
            owner: Arc::new(()),
            version,
            value,
        }));
        Ok(Self {
            running,
            saves: Mutex::new(()),
        })
    }

    pub fn snapshot(&self) -> Arc<Snapshot<C>> {
        Arc::clone(&self.running.borrow())
    }

    pub fn subscribe(&self) -> Subscription<C> {
        let mut rx = self.running.subscribe();
        rx.mark_changed();
        Subscription(rx)
    }

    /// Clones one complete model after releasing the watch read lock.
    pub fn begin(&self) -> Transaction<C>
    where
        C: Clone,
    {
        let base = self.snapshot();
        Transaction {
            candidate: base.value.clone(),
            base,
        }
    }

    /// Validates outside the lock. Only the exact base can be replaced.
    pub fn commit(&self, tx: Transaction<C>) -> Result<Arc<Snapshot<C>>, CommitError<C::Error>> {
        let Transaction { base, candidate } = tx;
        if !Arc::ptr_eq(&self.snapshot().owner, &base.owner) {
            return Err(CommitError::ForeignCenter);
        }
        candidate.validate().map_err(CommitError::Invalid)?;
        let version = base
            .version
            .checked_add(1)
            .ok_or(CommitError::VersionExhausted)?;
        let next = Arc::new(Snapshot {
            owner: base.owner.clone(),
            version,
            value: candidate,
        });
        // Hold base across the swap so no model destructor runs under the lock.
        if self.running.send_if_modified(|current| {
            if !Arc::ptr_eq(current, &base) {
                return false;
            }
            *current = next.clone();
            true
        }) {
            Ok(next)
        } else {
            Err(CommitError::Conflict)
        }
    }

    /// Revalidate an earlier local revision as a new commit. Does not save.
    pub fn rollback(
        &self,
        previous: &Snapshot<C>,
    ) -> Result<Arc<Snapshot<C>>, CommitError<C::Error>>
    where
        C: Clone,
    {
        let base = self.snapshot();
        if !Arc::ptr_eq(&base.owner, &previous.owner) {
            return Err(CommitError::ForeignCenter);
        }
        self.commit(Transaction {
            base,
            candidate: previous.value.clone(),
        })
    }
}

/// Latest-state subscription. No running-state lock escapes to the consumer.
pub struct Subscription<C>(watch::Receiver<Arc<Snapshot<C>>>);

impl<C> Subscription<C> {
    /// First returns current state, then the latest unseen revision. Cancel safe.
    /// After the center drops, drain the last unseen value then return None.
    pub async fn next(&mut self) -> Option<Arc<Snapshot<C>>> {
        self.0.changed().await.ok()?;
        Some(Arc::clone(&self.0.borrow_and_update()))
    }
}
