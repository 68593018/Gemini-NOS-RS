//! Interface observations available without the Linux adapter.
use std::collections::BTreeMap;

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
