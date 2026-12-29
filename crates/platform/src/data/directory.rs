//! One initialization directory per trusted instance. A request is a dependency,
//! not authorization. Only typed read capabilities survive preparation.
use super::{
    OrderedReader, OrderedStorage, PrefixReader, PrefixStorage, ReadHandle, Reader, Storage, Table,
    TableSpec, WriteHandle, share_table,
};
use nos_contract::PrefixKey;
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    hash::Hash,
    marker::PhantomData,
    sync::Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    Basic,
    Ordered,
    Prefix,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectoryError {
    Duplicate(&'static str),
    WrongSpec(&'static str),
    Missing(&'static str),
    Unsupported(&'static str, Capability),
    WrongInstance,
}

struct Requirement {
    name: &'static str,
    spec: TypeId,
    capability: Capability,
}
/// Typed, instance-bound initialization token. No reader or writer is stored here.
pub struct Request<R> {
    instance: Arc<()>,
    name: &'static str,
    capability: Capability,
    marker: PhantomData<fn() -> R>,
}
struct Registration {
    spec: TypeId,
    views: HashMap<Capability, Box<dyn Any + Send + Sync>>,
}

/// Mutable only during initialization. prepare consumes the directory.
#[derive(Default)]
pub struct Tables {
    instance: Arc<()>,
    tables: HashMap<&'static str, Registration>,
    needs: Vec<Requirement>,
}
/// Frozen directory. Dropping it does not invalidate previously acquired readers.
pub struct Prepared {
    instance: Arc<()>,
    tables: HashMap<&'static str, Registration>,
}

impl Tables {
    pub fn new() -> Self {
        Self::default()
    }

    fn request<S: TableSpec + 'static, R>(&mut self, capability: Capability) -> Request<R> {
        self.needs.push(Requirement {
            name: S::NAME,
            spec: TypeId::of::<S>(),
            capability,
        });
        Request {
            instance: self.instance.clone(),
            name: S::NAME,
            capability,
            marker: PhantomData,
        }
    }
    pub fn require<S: TableSpec + 'static>(&mut self) -> Request<Reader<S>> {
        self.request::<S, _>(Capability::Basic)
    }
    pub fn require_ordered<S: TableSpec<Key: Ord> + 'static>(
        &mut self,
    ) -> Request<OrderedReader<S>> {
        self.request::<S, _>(Capability::Ordered)
    }
    pub fn require_prefix<S: TableSpec<Key: PrefixKey> + 'static>(
        &mut self,
    ) -> Request<PrefixReader<S>> {
        self.request::<S, _>(Capability::Prefix)
    }

    fn register<S, B>(
        &mut self,
        storage: B,
        expose: impl FnOnce(&mut Registration, Reader<S>, Arc<ReadHandle<S, B>>),
    ) -> Result<WriteHandle<S, B>, DirectoryError>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Eq + Hash + Send + Sync,
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        let spec = TypeId::of::<S>();
        if let Some(existing) = self.tables.get(S::NAME) {
            return Err(if existing.spec == spec {
                DirectoryError::Duplicate(S::NAME)
            } else {
                DirectoryError::WrongSpec(S::NAME)
            });
        }
        let (writer, read) = share_table(Table::<S, B>::with_storage(storage));
        let read = Arc::new(read);
        let basic = Reader::new(read.clone());
        let mut entry = Registration {
            spec,
            views: HashMap::new(),
        };
        entry
            .views
            .insert(Capability::Basic, Box::new(basic.clone()));
        expose(&mut entry, basic, read);
        self.tables.insert(S::NAME, entry);
        Ok(writer)
    }

    /// Select the default HashMap. A public key must support the M1 change set.
    pub fn create<S>(&mut self) -> Result<WriteHandle<S>, DirectoryError>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Eq + Hash + Send + Sync,
        S::Entry: Send + Sync,
    {
        self.create_with::<S, _>(HashMap::new())
    }

    /// Register only Basic, regardless of other backend capabilities.
    pub fn create_with<S, B>(&mut self, storage: B) -> Result<WriteHandle<S, B>, DirectoryError>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Eq + Hash + Send + Sync,
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        self.register(storage, |_, _, _| {})
    }

    pub fn create_ordered<S, B>(&mut self, storage: B) -> Result<WriteHandle<S, B>, DirectoryError>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Ord + Hash + Send + Sync,
        B: OrderedStorage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        self.register(storage, |entry, basic, r| {
            entry
                .views
                .insert(Capability::Ordered, Box::new(OrderedReader::new(basic, r)));
        })
    }

    pub fn create_prefix<S, B>(&mut self, storage: B) -> Result<WriteHandle<S, B>, DirectoryError>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Eq + Hash + PrefixKey + Send + Sync,
        B: PrefixStorage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        self.register(storage, |entry, basic, r| {
            entry
                .views
                .insert(Capability::Prefix, Box::new(PrefixReader::new(basic, r)));
        })
    }

    pub fn create_ordered_prefix<S, B>(
        &mut self,
        storage: B,
    ) -> Result<WriteHandle<S, B>, DirectoryError>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Ord + Hash + PrefixKey + Send + Sync,
        B: OrderedStorage<Key = S::Key, Entry = S::Entry> + PrefixStorage + Send + Sync + 'static,
    {
        self.register(storage, |entry, basic, r| {
            entry.views.insert(
                Capability::Ordered,
                Box::new(OrderedReader::new(basic.clone(), r.clone())),
            );
            entry
                .views
                .insert(Capability::Prefix, Box::new(PrefixReader::new(basic, r)));
        })
    }

    /// Validate the entire dependency list before any reader can be obtained.
    /// On failure the caller must discard the unstarted instance and its writers.
    pub fn prepare(self) -> Result<Prepared, Vec<DirectoryError>> {
        let mut errors = Vec::new();
        for req in self.needs {
            match self.tables.get(req.name) {
                None => errors.push(DirectoryError::Missing(req.name)),
                Some(entry) if entry.spec != req.spec => {
                    errors.push(DirectoryError::WrongSpec(req.name))
                }
                Some(entry) if !entry.views.contains_key(&req.capability) => {
                    errors.push(DirectoryError::Unsupported(req.name, req.capability))
                }
                _ => {}
            }
        }
        if errors.is_empty() {
            Ok(Prepared {
                instance: self.instance,
                tables: self.tables,
            })
        } else {
            Err(errors)
        }
    }
}

impl Prepared {
    /// One name lookup and one checked downcast at startup. Cache the result.
    pub fn reader<R: 'static + Clone>(&self, request: &Request<R>) -> Result<R, DirectoryError> {
        if !Arc::ptr_eq(&self.instance, &request.instance) {
            return Err(DirectoryError::WrongInstance);
        }
        self.tables[request.name].views[&request.capability]
            .downcast_ref::<R>()
            .cloned()
            .ok_or(DirectoryError::WrongSpec(request.name))
    }
}
