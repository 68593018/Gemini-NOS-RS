//! Lock order: instance first, then at most one Data Core table.
//! Validators are trusted synchronous model code. No I/O or blocking callbacks.
use super::*;
use crate::data::WriteHandle;
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

mod history;
pub use history::{CommitInfo, HistoryInfo, HistoryLimits};
use history::{History, Reversible};
pub(super) fn idle() -> Result<()> {
    if ACTIVE.get() {
        Err(ConfigError::Reentrant)
    } else {
        Ok(())
    }
}
type Result<T> = std::result::Result<T, ConfigError>;
pub(super) type Rule = Box<dyn Fn(&Validation<'_>) -> Result<()> + Send + Sync>;

thread_local! { static ACTIVE: Cell<bool> = const { Cell::new(false) }; }
struct Scope<'a>(&'a Boundary);
impl<'a> Scope<'a> {
    fn enter(boundary: &'a Boundary) -> Result<Self> {
        if ACTIVE.replace(true) {
            Err(ConfigError::Reentrant)
        } else {
            Ok(Self(boundary))
        }
    }
}
impl Drop for Scope<'_> {
    fn drop(&mut self) {
        ACTIVE.set(false);
        if self.0.failed.load(Ordering::Acquire) || self.0.state.is_poisoned() {
            self.0.subscribers.close();
        }
    }
}

struct State {
    version: u64,
    writers: Slots,
    history: History,
    restored: bool,
}
pub(super) struct Boundary {
    state: RwLock<State>,
    failed: AtomicBool,
    pub(super) initializing: AtomicBool,
    pub(super) subscribers: Subscribers,
}
impl Boundary {
    pub(super) fn new(writers: Slots, limits: HistoryLimits) -> Self {
        Self {
            state: RwLock::new(State {
                version: 0,
                writers,
                history: History::new(limits),
                restored: false,
            }),
            initializing: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            subscribers: Subscribers::default(),
        }
    }
    pub(super) fn fail(&self, err: ConfigError) -> ConfigError {
        self.failed.store(true, Ordering::Release);
        err
    }
    pub(super) fn available(&self) -> Result<()> {
        if self.failed.load(Ordering::Acquire) || self.state.is_poisoned() {
            Err(ConfigError::Unavailable)
        } else {
            Ok(())
        }
    }
    pub(super) fn read<R>(&self, f: impl FnOnce(&Running<'_>) -> Result<R>) -> Result<R> {
        let _scope = Scope::enter(self)?;
        if self.initializing.load(Ordering::Acquire) {
            return Err(ConfigError::Unavailable);
        }
        self.available()?;
        #[cfg(test)]
        let timer = probe::wait();
        let state = self
            .state
            .read()
            .map_err(|_| self.fail(ConfigError::Unavailable))?;
        #[cfg(test)]
        let _held = probe::acquired(timer);
        self.available()?;
        let value = f(&Running {
            boundary: self,
            version: state.version,
            busy: Cell::new(false),
            history: &state.history,
            restored: state.restored,
        })?;
        self.available()?;
        Ok(value)
    }
}

/// Synchronous read scope. Use this view for every table in the same revision.
pub struct Running<'a> {
    boundary: &'a Boundary,
    history: &'a History,
    restored: bool,
    version: u64,
    busy: Cell<bool>,
}
impl Running<'_> {
    pub fn version(&self) -> u64 {
        self.version
    }
    fn check<S: TableSpec>(&self, t: &ConfigTable<S>) -> Result<()> {
        if !std::ptr::eq(self.boundary, t.instance.as_ref()) {
            return Err(ConfigError::ForeignInstance);
        }
        if self.busy.get() {
            return Err(ConfigError::Reentrant);
        }
        self.boundary.available()
    }
    /// Explicit full visit for display and export of one consistent revision.
    pub fn for_each<S: TableSpec>(
        &self,
        t: &ConfigTable<S>,
        visit: impl FnMut(&S::Key, &S::Entry),
    ) -> Result<()> {
        self.check(t)?;
        self.busy.set(true);
        let result = catch_unwind(AssertUnwindSafe(|| t.reader.with_all(visit)));
        self.busy.set(false);
        result
            .map_err(|_| self.boundary.fail(ConfigError::Panicked))?
            .map_err(|_| self.boundary.fail(ConfigError::Poisoned))
            .map(|_| ())
    }
    pub(super) fn lookup<S: TableSpec, R>(
        &self,
        t: &ConfigTable<S>,
        key: &S::Key,
        visit: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R> {
        self.check(t)?;
        self.busy.set(true);
        let result = catch_unwind(AssertUnwindSafe(|| t.reader.with_entry(key, visit)));
        self.busy.set(false);
        result
            .map_err(|_| self.boundary.fail(ConfigError::Panicked))?
            .map_err(|_| self.boundary.fail(ConfigError::Poisoned))
    }
    /// Running values remain immutable inside a read scope.
    /// ```compile_fail,E0594
    /// use nos_platform::{data::TableSpec,config::tables::{ConfigTable,Running}};
    /// fn mutate<S:TableSpec<Key=u32,Entry=u32>>(v:&Running<'_>,t:&ConfigTable<S>){
    ///     v.with_entry(t,&1,|value| *value.unwrap()=7).unwrap();
    /// }
    /// ```
    pub fn with_entry<S: TableSpec, R>(
        &self,
        t: &ConfigTable<S>,
        key: &S::Key,
        visit: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R> {
        self.check(t)?;
        (t.check)(key, None).map_err(ConfigError::Invalid)?;
        self.lookup(t, key, visit)
    }
}

/// Final logical contents under the transaction write lock.
pub struct Validation<'a> {
    running: Running<'a>,
    candidate: &'a Candidate,
    plans: &'a [Box<dyn Work + 'a>],
}
impl Validation<'_> {
    pub fn with_entry<S: TableSpec<Key: Eq + Hash, Entry: PartialEq> + 'static, R>(
        &self,
        t: &ConfigTable<S>,
        key: &S::Key,
        visit: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R> {
        self.running.check(t)?;
        (t.check)(key, None).map_err(ConfigError::Invalid)?;
        let spec = TypeId::of::<S>();
        if let Some(slot) = self.candidate.changes.get(&spec)
            && let Some(change) = slot.delta::<S>().get(key)
            && let Some(plan) = self.plans.iter().find(|p| p.spec() == spec)
        {
            let desired = change.desired.as_ref();
            if plan.len() == slot.delta::<S>().len() {
                return Ok(visit(desired));
            }
            // Mixed plan: PartialEq may ignore fields. A skipped row keeps
            // its exact stored value, even if the proposed value compares equal.
            return self.running.lookup(t, key, |current| {
                visit(if current == desired { current } else { desired })
            });
        }
        self.running.lookup(t, key, visit)
    }
    /// Final cardinality from backend length and effective changes only.
    pub fn len<S: TableSpec<Key: Eq + Hash, Entry: PartialEq> + 'static>(
        &self,
        t: &ConfigTable<S>,
    ) -> Result<usize> {
        self.running.check(t)?;
        let mut n = t.reader.len().map_err(|_| ConfigError::Poisoned)?;
        self.changed(t, |key| {
            let before = self.running.lookup(t, key, |x| x.is_some())?;
            let after = self.with_entry(t, key, |x| x.is_some())?;
            match (before, after) {
                (true, false) => n -= 1,
                (false, true) => n += 1,
                _ => {}
            }
            Ok(())
        })?;
        Ok(n)
    }
    /// Visit only effective keys. Query this view for related values.
    pub fn changed<S: TableSpec + 'static>(
        &self,
        t: &ConfigTable<S>,
        mut visit: impl FnMut(&S::Key) -> Result<()>,
    ) -> Result<()> {
        self.running.check(t)?;
        if let Some(plan) = self.plans.iter().find(|p| p.spec() == TypeId::of::<S>()) {
            for i in 0..plan.len() {
                visit(plan.key(i).downcast_ref().expect("typed key"))?;
            }
        }
        Ok(())
    }
}

type Erased = dyn Any + Send + Sync;
pub(super) type Prepare = fn(&Erased) -> Result<Box<dyn Work + '_>>;
pub(super) struct Pending {
    prepare: Prepare,
    data: Box<Erased>,
}
struct Bucket<S: TableSpec> {
    reader: Reader<S>,
    check: Check<S>,
    delta: Delta<S>,
}
impl Pending {
    pub(super) fn new<S: TableSpec<Key: Send + Sync, Entry: Send + Sync> + 'static>(
        t: &ConfigTable<S>,
    ) -> Self {
        Self {
            prepare: t.prepare,
            data: Box::new(Bucket::<S> {
                reader: t.reader.clone(),
                check: t.check,
                delta: HashMap::new(),
            }),
        }
    }
    pub(super) fn delta<S: TableSpec + 'static>(&self) -> &Delta<S> {
        &self
            .data
            .downcast_ref::<Bucket<S>>()
            .expect("typed bucket")
            .delta
    }
    pub(super) fn delta_mut<S: TableSpec + 'static>(&mut self) -> &mut Delta<S> {
        &mut self
            .data
            .downcast_mut::<Bucket<S>>()
            .expect("typed bucket")
            .delta
    }
}

pub(super) trait Work {
    fn stage(&self) -> Box<Erased>;
    fn seal(&mut self, image: Box<Erased>) -> Box<dyn Reversible>;
    fn spec(&self) -> TypeId;
    fn len(&self) -> usize;
    fn key(&self, i: usize) -> &dyn Any;
    fn record(&self, subs: &Subscribers, version: u64, wake: &mut Wake);
    fn apply(&mut self, w: &mut Erased, i: usize) -> Result<()>;
    fn undo(&mut self, w: &mut Erased, i: usize) -> Result<()>;
}
struct Row<'a, S: TableSpec> {
    key: &'a S::Key,
    desired: &'a Option<S::Entry>,
    before: Option<S::Entry>,
}
struct Plan<'a, S: TableSpec, B> {
    bucket: &'a Bucket<S>,
    rows: Vec<Row<'a, S>>,
    backend: std::marker::PhantomData<B>,
}
pub(super) fn prepare<S, B>(data: &Erased) -> Result<Box<dyn Work + '_>>
where
    S: TableSpec<Key: Clone + Eq + Hash + Send + Sync, Entry: Clone + PartialEq + Send + Sync>
        + 'static,
    B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
{
    let bucket = data.downcast_ref::<Bucket<S>>().expect("registered spec");
    let mut rows = Vec::new();
    for (key, change) in &bucket.delta {
        let effective = bucket
            .reader
            .with_entry(key, |current| {
                if current == change.desired.as_ref() {
                    Ok(false)
                } else if current == change.original.as_ref() {
                    Ok(true)
                } else {
                    Err(ConfigError::Conflict(S::NAME))
                }
            })
            .map_err(|_| ConfigError::Poisoned)??;
        if effective {
            (bucket.check)(key, change.desired.as_ref()).map_err(ConfigError::Invalid)?;
            rows.push(Row::<S> {
                key,
                desired: &change.desired,
                before: None,
            });
        }
    }
    #[cfg(test)]
    probe::allocation(rows.capacity() * size_of::<Row<S>>() + size_of::<Plan<S, B>>());
    Ok(Box::new(Plan::<S, B> {
        bucket,
        rows,
        backend: std::marker::PhantomData,
    }))
}

impl<S, B> Work for Plan<'_, S, B>
where
    S: TableSpec<Key: Clone + Eq + Hash + Send + Sync, Entry: Clone + PartialEq + Send + Sync>
        + 'static,
    B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
{
    fn stage(&self) -> Box<Erased> {
        self.capture()
    }
    fn seal(&mut self, image: Box<Erased>) -> Box<dyn Reversible> {
        self.finish(image)
    }
    fn spec(&self) -> TypeId {
        TypeId::of::<S>()
    }
    fn len(&self) -> usize {
        self.rows.len()
    }
    fn key(&self, i: usize) -> &dyn Any {
        self.rows[i].key
    }
    fn record(&self, subs: &Subscribers, version: u64, wake: &mut Wake) {
        subs.record::<S>(version, self.rows.iter().map(|row| row.key), wake);
    }
    fn apply(&mut self, w: &mut Erased, i: usize) -> Result<()> {
        let row = &mut self.rows[i];
        // Move out the exact preimage, even when PartialEq ignores fields.
        row.before = replace::<S, B>(w, row.key, row.desired.clone())?;
        Ok(())
    }
    fn undo(&mut self, w: &mut Erased, i: usize) -> Result<()> {
        let row = &mut self.rows[i];
        replace::<S, B>(w, row.key, row.before.take())?;
        Ok(())
    }
}
fn replace<S, B>(w: &mut Erased, key: &S::Key, value: Option<S::Entry>) -> Result<Option<S::Entry>>
where
    S: TableSpec<Key: Clone + Eq + Hash + Send + Sync> + 'static,
    B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
{
    let writer = w
        .downcast_mut::<WriteHandle<S, B>>()
        .expect("registered writer");
    match value {
        Some(v) => writer.upsert(key.clone(), v),
        None => writer.remove(key),
    }
    .map_err(|_| ConfigError::Poisoned)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitResult {
    pub version: u64,
    /// Zero means no change, including fully idempotent transactions.
    pub changed: usize,
}

impl ConfigCenter {
    /// Register pure incremental rules during exclusive initialization.
    /// Rules must use the supplied final view and must not perform I/O.
    pub fn add_validator(
        &mut self,
        rule: impl Fn(&Validation<'_>) -> Result<()> + Send + Sync + 'static,
    ) -> Result<()> {
        if self.with_running(|v| Ok(v.version() != 0 || v.restored))? {
            return Err(ConfigError::AlreadyStarted);
        }
        self.rules.push(Box::new(rule));
        Ok(())
    }
    /// Borrowed values and the view cannot outlive this synchronous call.
    /// ```compile_fail
    /// use nos_platform::config::tables::ConfigCenter;
    /// fn escape(c:&ConfigCenter){let _=c.with_running(|v|Ok(async move{v.version()}));}
    /// ```
    pub fn with_running<R>(&self, f: impl FnOnce(&Running<'_>) -> Result<R>) -> Result<R> {
        self.instance.read(f)
    }

    /// Clears the candidate on success only. Ordinary errors leave it editable.
    pub fn commit(&self, candidate: &mut Candidate) -> Result<CommitResult> {
        if !Arc::ptr_eq(&self.instance, &candidate.instance) {
            return Err(ConfigError::ForeignInstance);
        }
        let result = self.transact(|state, wake| self.execute(candidate, state, wake, None))?;
        candidate.changes.clear();
        candidate.len = 0;
        Ok(result)
    }
    /// Target is a local version in the retained suffix, including its base.
    pub fn rollback(&self, target: u64) -> Result<CommitResult> {
        self.inverse(Some(target), None)
    }
    /// Select the previous revision and check the optional CLI guard under one lock.
    pub fn rollback_previous(&self, expected: Option<u64>) -> Result<CommitResult> {
        self.inverse(None, expected)
    }
    fn inverse(&self, target: Option<u64>, expected: Option<u64>) -> Result<CommitResult> {
        self.transact(|state, wake| {
            let mut tx = self.begin();
            if expected.is_some_and(|v| v != state.version) {
                return Err(ConfigError::Conflict("stale rollback"));
            }
            let target = target
                .or_else(|| state.version.checked_sub(1))
                .ok_or(ConfigError::HistoryUnavailable)?;
            state.history.reverse(&mut tx, state.version, target)?;
            self.execute(&tx, state, wake, None)
        })
    }
    pub(super) fn restore(&self, tx: &Candidate, version: u64) -> Result<()> {
        self.transact(|state, wake| self.execute(tx, state, wake, Some(version)))
            .map(|_| ())
    }
    fn transact(
        &self,
        f: impl FnOnce(&mut State, &mut Wake) -> Result<CommitResult>,
    ) -> Result<CommitResult> {
        let _scope = Scope::enter(&self.instance)?;
        self.instance.available()?;
        let mut wake = Wake::default();
        let result = catch_unwind(AssertUnwindSafe(|| {
            #[cfg(test)]
            let timer = probe::wait();
            let mut state = self
                .instance
                .state
                .write()
                .map_err(|_| self.instance.fail(ConfigError::Unavailable))?;
            #[cfg(test)]
            let _held = probe::acquired(timer);
            self.instance.available()?;
            match f(&mut state, &mut wake) {
                Err(e @ (ConfigError::Poisoned | ConfigError::UndoFailed)) => {
                    Err(self.instance.fail(e))
                }
                result => result,
            }
        }))
        .map_err(|_| self.instance.fail(ConfigError::Panicked))??;
        drop(_scope);
        wake.send();

        Ok(result)
    }

    fn execute(
        &self,
        candidate: &Candidate,
        state: &mut State,
        wake: &mut Wake,
        restore: Option<u64>,
    ) -> Result<CommitResult> {
        #[cfg(test)]
        let start = restore.map(|_| std::time::Instant::now());
        let mut plans = Vec::with_capacity(candidate.changes.len());
        let mut changed = 0;
        for slot in candidate.changes.values() {
            let plan = (slot.prepare)(&*slot.data)?;
            if plan.len() > 0 {
                changed += plan.len();
                plans.push(plan);
            }
        }
        if changed == 0 && restore.is_none() {
            return Ok(CommitResult {
                version: state.version,
                changed,
            });
        }
        let version = match restore {
            Some(v) => v,
            None => state
                .version
                .checked_add(1)
                .ok_or(ConfigError::VersionExhausted)?,
        };
        let view = Validation {
            running: Running {
                boundary: &self.instance,
                version: state.version,
                busy: Cell::new(false),
                history: &state.history,
                restored: state.restored,
            },
            candidate,
            plans: &plans,
        };

        for rule in &self.rules {
            rule(&view)?;
        }
        self.instance.available()?;
        #[cfg(test)]
        if let Some(start) = start {
            VALIDATION.set(start.elapsed().as_nanos());
        }
        // Allocate all reverse-order journal slots before the first write.
        let mut journal = Vec::with_capacity(changed);
        #[cfg(test)]
        probe::allocation(
            journal.capacity() * size_of::<(usize, usize)>()
                + plans.capacity() * size_of::<Box<dyn Work>>(),
        );
        let draft = if restore.is_none() {
            state.history.stage(&plans, changed)
        } else {
            None
        };
        let result = apply(&mut plans, &mut state.writers, &mut journal);
        if let Err(error) = result {
            for (p, i) in journal.into_iter().rev() {
                let plan = &mut plans[p];
                let writer = state.writers.get_mut(&plan.spec()).expect("registered");
                #[cfg(test)]
                probe::undo()?;
                plan.undo(&mut **writer, i)
                    .map_err(|_| ConfigError::UndoFailed)?;
            }
            return Err(error);
        }
        state.version = version;
        if restore.is_some() {
            state.restored = true;
            return Ok(CommitResult { version, changed });
        }
        state.history.publish(version, changed, &mut plans, draft);
        let subs = &self.instance.subscribers;
        if subs.active() {
            #[cfg(test)]
            let start = probe::wait();
            for plan in &plans {
                plan.record(subs, version, wake);
            }
            #[cfg(test)]
            if let Some(start) = start {
                probe::REGISTER.set(Some((start, start.elapsed())));
            }
        }
        Ok(CommitResult { version, changed })
    }
}

fn apply(
    plans: &mut [Box<dyn Work + '_>],
    writers: &mut Slots,
    journal: &mut Vec<(usize, usize)>,
) -> Result<()> {
    #[cfg(test)]
    probe::checkpoint(0)?;
    for (p, plan) in plans.iter_mut().enumerate() {
        let writer = writers.get_mut(&plan.spec()).expect("registered");
        for i in 0..plan.len() {
            plan.apply(&mut **writer, i)?;
            journal.push((p, i));
            #[cfg(test)]
            probe::checkpoint(journal.len())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod probe;
#[cfg(test)]
mod tests;

#[cfg(test)]
thread_local! {static VALIDATION:Cell<u128>=const{Cell::new(0)};}
#[cfg(test)]
pub(super) fn validation_time() -> u128 {
    VALIDATION.get()
}
