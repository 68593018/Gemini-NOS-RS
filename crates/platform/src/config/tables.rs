//! Independent configuration tables. Only the center owns Running writers.
//! Models and backends must have value semantics (no mutable shared aliases).
use crate::data::{DirectoryError, Prepared, Reader, Request, Storage, TableSpec, Tables};
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    hash::Hash,
    sync::Arc,
};

type Slots = HashMap<TypeId, Box<dyn Any + Send + Sync>>;
type Check<S> =
    fn(&<S as TableSpec>::Key, Option<&<S as TableSpec>::Entry>) -> Result<(), &'static str>;

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Directory(DirectoryError),
    Invalid(&'static str),
    ForeignInstance,
    Poisoned,
}

/// Initialization only. Freeze consumes the builder.
/// ```compile_fail
/// use nos_platform::config::tables::ConfigTables;
/// let builder = ConfigTables::default();
/// let center = builder.freeze();
/// let _ = builder.freeze();
/// ```
#[derive(Default)]
pub struct ConfigTables {
    directory: Tables,
    writers: Slots,
}

/// Issued only by successful registration. S identifies the owning model.
pub struct Registration<S: TableSpec> {
    request: Request<Reader<S>>,
    check: Check<S>,
}

impl ConfigTables {
    /// Transfer exclusive ownership. Check initial contents once at startup.
    /// The pure model check validates keys even with None (lookup/deletion).
    pub fn register<S, B>(
        &mut self,
        storage: B,
        check: Check<S>,
    ) -> Result<Registration<S>, ConfigError>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Eq + Hash + Send + Sync + 'static,
        S::Entry: Clone + PartialEq + Send + Sync + 'static,
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        for (key, value) in storage.iter() {
            check(key, Some(value)).map_err(ConfigError::Invalid)?;
        }
        let writer = self
            .directory
            .create_with::<S, _>(storage)
            .map_err(ConfigError::Directory)?;
        self.writers.insert(TypeId::of::<S>(), Box::new(writer));
        Ok(Registration {
            request: self.directory.require::<S>(),
            check,
        })
    }

    pub fn freeze(self) -> Result<ConfigCenter, Vec<DirectoryError>> {
        Ok(ConfigCenter {
            directory: self.directory.prepare()?,
            writers: self.writers,
            instance: Arc::new(()),
        })
    }
}

/// Frozen. No raw reader or writer escapes the configuration boundary.
/// ```compile_fail
/// use nos_platform::config::tables::ConfigCenter;
/// fn steal(center: ConfigCenter) { let _ = center.writers; }
/// ```
pub struct ConfigCenter {
    directory: Prepared,
    #[allow(dead_code)] // Retain the unique writers for the future transaction boundary.
    writers: Slots,
    instance: Arc<()>,
}

impl ConfigCenter {
    pub fn table<S: TableSpec + 'static>(
        &self,
        registration: &Registration<S>,
    ) -> Result<ConfigTable<S>, DirectoryError> {
        Ok(ConfigTable {
            instance: self.instance.clone(),
            reader: self.directory.reader(&registration.request)?,
            check: registration.check,
        })
    }

    pub fn begin(&self) -> Candidate {
        Candidate {
            instance: self.instance.clone(),
            changes: HashMap::new(),
            len: 0,
        }
    }
}

/// Cache once. Visitors must be short, synchronous, and non-reentrant.
pub struct ConfigTable<S: TableSpec> {
    instance: Arc<()>,
    reader: Reader<S>,
    check: Check<S>,
}

impl<S: TableSpec> ConfigTable<S> {
    pub fn with_entry<R>(
        &self,
        key: &S::Key,
        visit: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R, ConfigError> {
        (self.check)(key, None).map_err(ConfigError::Invalid)?;
        self.reader
            .with_entry(key, visit)
            .map_err(|_| ConfigError::Poisoned)
    }
}

struct Change<V> {
    original: Option<V>,
    desired: Option<V>,
}
type Delta<S> = HashMap<<S as TableSpec>::Key, Change<<S as TableSpec>::Entry>>;

/// Owner-local overlay. No task, snapshot, or retained lock.
/// ```compile_fail,E0308
/// use nos_platform::{config::tables::{Candidate,ConfigTable}, data::TableSpec};
/// fn wrong<S:TableSpec<Key=u64,Entry=u64>+'static>(a:&mut Candidate,t:&ConfigTable<S>) {
///     a.edit(t, "eth0", Some(1)).unwrap();
/// }
/// ```
pub struct Candidate {
    instance: Arc<()>,
    changes: Slots,
    len: usize,
}

impl Candidate {
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn cancel(self) {}

    fn validate<S: TableSpec>(
        &self,
        table: &ConfigTable<S>,
        key: &S::Key,
        value: Option<&S::Entry>,
    ) -> Result<(), ConfigError> {
        if !Arc::ptr_eq(&self.instance, &table.instance) {
            return Err(ConfigError::ForeignInstance);
        }
        (table.check)(key, value).map_err(ConfigError::Invalid)
    }

    /// Some upserts, None deletes. A missing deletion is idempotent.
    pub fn edit<S>(
        &mut self,
        table: &ConfigTable<S>,
        key: S::Key,
        desired: Option<S::Entry>,
    ) -> Result<(), ConfigError>
    where
        S: TableSpec + 'static,
        S::Key: Eq + Hash + Send + Sync,
        S::Entry: Clone + PartialEq + Send + Sync,
    {
        self.validate(table, &key, desired.as_ref())?;
        let id = TypeId::of::<S>();
        if let Some(slot) = self.changes.get_mut(&id) {
            let delta = slot.downcast_mut::<Delta<S>>().expect("slot keyed by spec");
            if let Some(change) = delta.get_mut(&key) {
                if desired == change.original {
                    delta.remove(&key);
                    self.len -= 1;
                    if delta.is_empty() {
                        self.changes.remove(&id);
                    } else if delta.capacity() / 4 > delta.len() {
                        delta.shrink_to_fit();
                    }
                } else {
                    change.desired = desired;
                }
                return Ok(());
            }
        }
        let original = table
            .reader
            .get_cloned(&key)
            .map_err(|_| ConfigError::Poisoned)?;
        if desired != original {
            self.changes
                .entry(id)
                .or_insert_with(|| Box::<Delta<S>>::default())
                .downcast_mut::<Delta<S>>()
                .expect("slot keyed by spec")
                .insert(key, Change { original, desired });
            self.len += 1;
        }
        Ok(())
    }

    /// A tombstone is a hit. Only untouched keys consult live Running.
    pub fn with_entry<S: TableSpec<Key: Eq + Hash> + 'static, R>(
        &self,
        table: &ConfigTable<S>,
        key: &S::Key,
        visit: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R, ConfigError> {
        self.validate(table, key, None)?;
        if let Some(slot) = self.changes.get(&TypeId::of::<S>())
            && let Some(change) = slot
                .downcast_ref::<Delta<S>>()
                .expect("slot keyed by spec")
                .get(key)
        {
            return Ok(visit(change.desired.as_ref()));
        }
        table
            .reader
            .with_entry(key, visit)
            .map_err(|_| ConfigError::Poisoned)
    }
}

#[cfg(test)]
mod tests;
