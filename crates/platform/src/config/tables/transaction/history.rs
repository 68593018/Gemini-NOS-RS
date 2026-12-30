use super::*;
use std::{collections::VecDeque, time::SystemTime};

/// Either zero disables history. Limits count records and total effective rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct HistoryLimits {
    pub records: usize,
    pub keys: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryInfo {
    pub oldest_target: u64,
    pub current: u64,
    pub records: usize,
    pub keys: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitInfo {
    pub version: u64,
    pub timestamp: SystemTime,
    pub changed: usize,
    pub tables: usize,
}

pub(in crate::config::tables) trait Reversible: Send + Sync {
    fn reverse(&self, tx: &mut Candidate);
}
struct Images<S: TableSpec> {
    reader: Reader<S>,
    check: Check<S>,
    prepare: Prepare,
    rows: Vec<Image<S>>,
}
struct Image<S: TableSpec> {
    key: S::Key,
    before: Option<S::Entry>,
    after: Option<S::Entry>,
}
impl<S: TableSpec<Key: Clone + Eq + Hash + Send + Sync, Entry: Clone + Send + Sync> + 'static>
    Reversible for Images<S>
{
    fn reverse(&self, tx: &mut Candidate) {
        let delta = tx
            .changes
            .entry(TypeId::of::<S>())
            .or_insert_with(|| Pending {
                prepare: self.prepare,
                data: Box::new(Bucket::<S> {
                    reader: self.reader.clone(),
                    check: self.check,
                    delta: HashMap::new(),
                }),
            })
            .delta_mut::<S>();
        // Newest After is the expected Running. Oldest Before wins.
        for row in &self.rows {
            let edit = delta.entry(row.key.clone()).or_insert_with(|| {
                tx.len += 1;
                Change {
                    original: row.after.clone(),
                    desired: None,
                }
            });
            edit.desired = row.before.clone();
        }
    }
}
impl<S, B> Plan<'_, S, B>
where
    S: TableSpec<Key: Clone + Eq + Hash + Send + Sync, Entry: Clone + PartialEq + Send + Sync>
        + 'static,
    B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
{
    pub(super) fn capture(&self) -> Box<Erased> {
        Box::new(Images::<S> {
            reader: self.bucket.reader.clone(),
            check: self.bucket.check,
            prepare: prepare::<S, B>,
            rows: self
                .rows
                .iter()
                .map(|row| Image::<S> {
                    key: row.key.clone(),
                    before: None,
                    after: row.desired.clone(),
                })
                .collect(),
        })
    }
    pub(super) fn finish(&mut self, draft: Box<Erased>) -> Box<dyn Reversible> {
        let mut images = draft.downcast::<Images<S>>().expect("matched plan");
        for (image, row) in images.rows.iter_mut().zip(&mut self.rows) {
            image.before = row.before.take();
        }
        images
    }
}
struct CommitRecord {
    info: CommitInfo,
    changes: Vec<Box<dyn Reversible>>,
}
pub(super) struct History {
    pub(super) limits: HistoryLimits,
    records: VecDeque<CommitRecord>,
    keys: usize,
}
pub(super) struct Draft {
    images: Vec<Box<Erased>>,
    changes: Vec<Box<dyn Reversible>>,
}
impl History {
    pub(super) fn new(limits: HistoryLimits) -> Self {
        Self {
            limits,
            records: VecDeque::new(),
            keys: 0,
        }
    }
    pub(super) fn stage(&mut self, plans: &[Box<dyn Work + '_>], changed: usize) -> Option<Draft> {
        if self.limits.records == 0
            || changed > self.limits.keys
            || self.records.try_reserve(1).is_err()
        {
            return None;
        }
        Some(Draft {
            images: plans.iter().map(|p| p.stage()).collect(),
            changes: Vec::with_capacity(plans.len()),
        })
    }
    pub(super) fn publish(
        &mut self,
        version: u64,
        changed: usize,
        plans: &mut [Box<dyn Work + '_>],
        draft: Option<Draft>,
    ) {
        #[cfg(test)]
        let start = probe::wait();
        let Some(mut draft) = draft else {
            // A gap invalidates the entire older suffix, but only after successful apply.
            self.records.clear();
            self.keys = 0;
            return;
        };
        for (plan, image) in plans.iter_mut().zip(draft.images) {
            draft.changes.push(plan.seal(image));
        }
        #[cfg(test)]
        let eviction = probe::wait();
        while self.records.len() >= self.limits.records || self.keys > self.limits.keys - changed {
            self.keys -= self.records.pop_front().unwrap().info.changed;
        }
        #[cfg(test)]
        if let Some(t) = eviction {
            probe::EVICT.set(t.elapsed().as_nanos());
        }
        self.keys += changed;
        self.records.push_back(CommitRecord {
            info: CommitInfo {
                version,
                timestamp: SystemTime::now(),
                changed,
                tables: plans.len(),
            },
            changes: draft.changes,
        });
        #[cfg(test)]
        if let Some(t) = start {
            probe::HISTORY.set(t.elapsed().as_nanos());
        }
    }
    pub(super) fn reverse(&self, tx: &mut Candidate, current: u64, target: u64) -> Result<()> {
        let distance = current
            .checked_sub(target)
            .filter(|d| *d <= self.records.len() as u64)
            .ok_or(ConfigError::HistoryUnavailable)?;
        for record in self.records.iter().rev().take(distance as usize) {
            for table in &record.changes {
                table.reverse(tx);
            }
        }
        Ok(())
    }
}
impl Running<'_> {
    pub fn history(&self) -> HistoryInfo {
        HistoryInfo {
            oldest_target: self.version - self.history.records.len() as u64,
            current: self.version,
            records: self.history.records.len(),
            keys: self.history.keys,
        }
    }
    pub fn commit_info(&self, version: u64) -> Option<CommitInfo> {
        let index = version
            .checked_sub(self.history().oldest_target)?
            .checked_sub(1)?;
        self.history
            .records
            .get(usize::try_from(index).ok()?)
            .map(|r| r.info)
    }
}
