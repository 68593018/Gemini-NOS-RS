use super::*;
use std::{
    cell::RefCell,
    sync::{Arc, Barrier},
    time::Instant,
};
#[derive(Default, Clone, Copy)]
pub(super) struct Metrics {
    pub wait: u128,
    pub hold: u128,
    pub writes: usize,
    pub undone: usize,
    pub bytes: usize,
}
thread_local! {
 pub(super) static EVICT:Cell<u128>=const{Cell::new(0)};
 pub(super) static HISTORY:Cell<u128>=const{Cell::new(0)};
    pub(super) static REGISTER:Cell<Option<(Instant,std::time::Duration)>>=const{Cell::new(None)};
    pub(super) static FAIL:Cell<Option<usize>>=const{Cell::new(None)};
    pub(super) static UNDO:Cell<bool>=const{Cell::new(false)};
    pub(super) static PAUSE:RefCell<Option<(usize,Arc<Barrier>)>>=const{RefCell::new(None)};
    pub(super) static TIMING:Cell<bool>=const{Cell::new(false)};
    pub(super) static METRICS:Cell<Metrics>=Cell::default();
}
pub(super) fn wait() -> Option<Instant> {
    TIMING.get().then(Instant::now)
}
pub(super) struct Hold(Option<Instant>);
pub(super) fn acquired(start: Option<Instant>) -> Hold {
    Hold(start.map(|s| {
        let now = Instant::now();
        let mut m = METRICS.get();
        m.wait += (now - s).as_nanos();
        METRICS.set(m);
        now
    }))
}
impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(s) = self.0 {
            let mut m = METRICS.get();
            m.hold += s.elapsed().as_nanos();
            METRICS.set(m);
        }
    }
}
pub(super) fn checkpoint(n: usize) -> Result<()> {
    if n > 0 {
        let mut m = METRICS.get();
        m.writes += 1;
        METRICS.set(m);
    }
    PAUSE.with_borrow(|p| {
        if let Some((at, b)) = p
            && *at == n
        {
            b.wait();
            b.wait();
        }
    });
    if FAIL.get() == Some(n) {
        Err(ConfigError::Execution)
    } else {
        Ok(())
    }
}
pub(super) fn undo() -> Result<()> {
    if UNDO.get() {
        return Err(ConfigError::UndoFailed);
    }
    let mut m = METRICS.get();
    m.undone += 1;
    METRICS.set(m);
    Ok(())
}
pub(super) fn allocation(bytes: usize) {
    let mut m = METRICS.get();
    m.bytes += bytes;
    METRICS.set(m);
}
