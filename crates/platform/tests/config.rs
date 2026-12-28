use nos_platform::config::{CommitError::*, *};
use std::sync::{
    Arc, Barrier,
    atomic::{AtomicUsize, Ordering},
};
use std::task::{Context, Waker};
use std::thread;

#[derive(Debug, Clone, PartialEq)]
struct Pool {
    first: u64,
    last: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct Plan {
    pool: Pool,
    selected: u64,
    total: u64,
}

fn plan(n: u64) -> Plan {
    Plan {
        pool: Pool {
            first: n,
            last: n + 1,
        },
        selected: n,
        total: 2,
    }
}

impl Validate for Plan {
    type Error = &'static str;
    fn validate(&self) -> Result<(), Self::Error> {
        if self.pool.first == 0 {
            return Err("zero");
        }
        if self.pool.first > self.pool.last {
            return Err("range");
        }
        if !(self.pool.first..=self.pool.last).contains(&self.selected) {
            return Err("reference");
        }
        if self.total != self.pool.last - self.pool.first + 1 {
            return Err("total");
        }
        Ok(())
    }
}

fn pending<T>(f: impl Future<Output = T>) {
    assert!(
        std::pin::pin!(f)
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending()
    );
}

fn run(test: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(test);
}

#[test]
fn initial_candidate_cancel_commit_and_foreign_identity() {
    assert!(matches!(Config::new(plan(0)), Err("zero")));
    let c = Config::new(plan(1)).unwrap();
    let s = c.snapshot();
    let mut tx = c.begin();
    assert_eq!(tx.base_version(), 0);
    tx.edit().pool = plan(5).pool;
    tx.edit().selected = 5;
    assert_eq!(c.snapshot().value(), &plan(1));
    drop(tx);
    assert!(Arc::ptr_eq(&s, &c.snapshot()));
    let other = Config::new(plan(1)).unwrap();
    assert!(matches!(c.commit(other.begin()), Err(ForeignCenter)));
    assert!(matches!(c.rollback(&other.snapshot()), Err(ForeignCenter)));
    let mut tx = c.begin();
    tx.edit().pool = plan(5).pool;
    tx.edit().selected = 5;
    let result = c.commit(tx).unwrap();
    assert_eq!((result.version(), result.value()), (1, &plan(5)));
    assert!(Arc::ptr_eq(&result, &c.snapshot()));
    assert_eq!(s.value(), &plan(1));
    assert_eq!(c.commit(c.begin()).unwrap().version(), 2);
}

#[test]
fn validation_and_conflict_leave_running_and_watch_unchanged() {
    run(async {
        let c = Config::new(plan(1)).unwrap();
        let mut sub = c.subscribe();
        let first = sub.next().await.unwrap();
        let mut bad = plan(2);
        bad.pool.last = 1;
        for (value, error) in [
            (plan(0), "zero"),
            (bad, "range"),
            (
                Plan {
                    selected: 9,
                    ..plan(1)
                },
                "reference",
            ),
            (
                Plan {
                    total: 9,
                    ..plan(1)
                },
                "total",
            ),
        ] {
            let mut tx = c.begin();
            *tx.edit() = value;
            assert!(matches!(c.commit(tx),Err(Invalid(e)) if e==error));
            assert!(Arc::ptr_eq(&first, &c.snapshot()));
            pending(sub.next());
        }
        let stale = c.begin();
        let winner = c.commit(c.begin()).unwrap();
        assert!(Arc::ptr_eq(&winner, &sub.next().await.unwrap()));
        assert!(matches!(c.commit(stale), Err(Conflict)));
        assert!(Arc::ptr_eq(&winner, &c.snapshot()));
        pending(sub.next());
    });
}

#[test]
fn publication_during_validation_rejects_stale_candidate() {
    #[derive(Debug, Clone)]
    struct Paused(Option<Arc<Barrier>>);
    impl Validate for Paused {
        type Error = ();
        fn validate(&self) -> Result<(), ()> {
            if let Some(b) = &self.0 {
                b.wait();
                b.wait();
            }
            Ok(())
        }
    }
    let c = Config::new(Paused(None)).unwrap();
    let gate = Arc::new(Barrier::new(2));
    let mut tx = c.begin();
    tx.edit().0 = Some(gate.clone());
    thread::scope(|scope| {
        let other = scope.spawn(|| c.commit(tx));
        gate.wait();
        assert_eq!(c.commit(c.begin()).unwrap().version(), 1);
        gate.wait();
        assert!(matches!(other.join().unwrap(), Err(Conflict)));
    });
    assert_eq!(c.snapshot().version(), 1);
    assert!(c.snapshot().value().0.is_none());
}

#[test]
fn concurrent_readers_only_see_complete_revisions() {
    let c = Config::new(plan(1)).unwrap();
    let gate = Barrier::new(5);
    let initial = c.snapshot();
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                assert!(Arc::ptr_eq(&initial, &c.snapshot()));
                for i in 1..=500 {
                    gate.wait();
                    let s = c.snapshot();
                    assert!([i - 1, i].contains(&s.version()));
                    assert_eq!(s.value(), &plan(s.version() + 1));
                    gate.wait();
                }
            });
        }
        for i in 1..=500 {
            let mut tx = c.begin();
            *tx.edit() = plan(i + 1);
            gate.wait();
            c.commit(tx).unwrap();
            gate.wait();
        }
    });
    assert_eq!(initial.value(), &plan(1));
    assert_eq!(c.snapshot().version(), 500);
}

#[test]
fn latest_cancel_rollback_close_and_release() {
    run(async {
        let c = Config::new(plan(1)).unwrap();
        let mut fast = c.subscribe();
        let old = fast.next().await.unwrap();
        pending(fast.next());
        let mut tx = c.begin();
        *tx.edit() = plan(2);
        let second = c.commit(tx).unwrap();
        let mut slow = c.subscribe();
        assert!(Arc::ptr_eq(&second, &slow.next().await.unwrap()));
        assert!(Arc::ptr_eq(&second, &fast.next().await.unwrap()));
        c.commit(c.begin()).unwrap();
        let rollback = c.rollback(&old).unwrap();
        assert_eq!((rollback.version(), rollback.value()), (3, &plan(1)));
        assert!(Arc::ptr_eq(&rollback, &fast.next().await.unwrap()));
        let weak = Arc::downgrade(&rollback);
        let tx = c.begin();
        drop(rollback);
        drop(c);
        assert!(fast.next().await.is_none());
        assert_eq!(slow.next().await.unwrap().version(), 3);
        assert!(slow.next().await.is_none());
        drop((slow, fast));
        assert!(weak.upgrade().is_some());
        drop(tx);
        assert!(weak.upgrade().is_none());
        assert_eq!(old.value(), &plan(1));
    });
}

#[test]
fn rollback_revalidates_before_publishing() {
    #[derive(Clone, Debug)]
    struct Count(Arc<AtomicUsize>);
    impl Validate for Count {
        type Error = ();
        fn validate(&self) -> Result<(), ()> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let c = Config::new(Count(calls.clone())).unwrap();
    let old = c.snapshot();
    let mut tx = c.begin();
    tx.edit().0 = Arc::new(AtomicUsize::new(0));
    c.commit(tx).unwrap();
    c.rollback(&old).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn closing_wakes_already_waiting_consumer() {
    struct Signal(AtomicUsize);
    impl std::task::Wake for Signal {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let c = Config::new(plan(1)).unwrap();
    let mut sub = c.subscribe();
    run(async {
        sub.next().await.unwrap();
    });
    let signal = Arc::new(Signal(AtomicUsize::new(0)));
    let waker = Waker::from(signal.clone());
    let mut cx = Context::from_waker(&waker);
    let mut wait = std::pin::pin!(sub.next());
    assert!(wait.as_mut().poll(&mut cx).is_pending());
    drop(c);
    assert!(signal.0.load(Ordering::SeqCst) > 0);
    assert!(matches!(wait.poll(&mut cx), std::task::Poll::Ready(None)));
}
