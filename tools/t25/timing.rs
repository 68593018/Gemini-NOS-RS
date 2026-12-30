use super::*;
use crate::data::SubscriptionUpdate::*;
use std::{fs, hint::black_box, num::NonZeroUsize, time::Instant};
fn resources() -> (u64, u64, u64, usize, usize) {
    let mem = fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let field = |k: &str| {
        mem.lines()
            .find(|l| l.starts_with(k))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    };
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    let ticks = stat
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .skip(11)
        .take(2)
        .map(|x| x.parse::<u64>().unwrap())
        .sum();
    let count = |dir| fs::read_dir(dir).unwrap().count();
    (
        field("Rss:"),
        field("Pss:"),
        ticks,
        count("/proc/self/task"),
        count("/proc/self/fd"),
    )
}
fn trial<S: TableSpec<Key = u64, Entry = u64> + 'static>(
    l: &Lab,
    t: &ConfigTable<S>,
    n: u64,
    k: u64,
    count: usize,
    mode: &str,
    r: u64,
) {
    let cap = match mode {
        "overflow" => 1,
        "paused" => 2048,
        _ => k.max(32) as usize,
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut subs = (0..count)
        .map(|_| t.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap())
        .collect::<Vec<_>>();
    let mut extra =
        (mode == "cross").then(|| l.c.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap());
    let mut scans = 0;
    let mut scan = |s: &mut ConfigSubscription<S>| {
        let start = Instant::now();
        s.resync(|_, v| {
            black_box(v);
            Ok(())
        })
        .unwrap();
        scans += start.elapsed().as_nanos();
    };
    for s in &mut subs {
        scan(s)
    }
    if let Some(s) = &mut extra {
        s.resync(|_, _| Ok(())).unwrap();
    }
    let mut ns = vec![];
    let (
        mut wait,
        mut hold,
        mut reg,
        mut take,
        mut lag,
        mut work,
        mut delivered,
        mut batches,
        mut over,
    ) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
    let reps = (40000 / k).clamp(100, 4000);
    let before = resources();
    let wall = Instant::now();
    let base = l.center.with_running(|v| Ok(v.version())).unwrap() + 100000000;
    for i in 0..reps {
        let mut tx = l.center.begin();
        for j in 0..k {
            let key = if mode == "hot" {
                1
            } else {
                (i * k + j) * 7919 % n + 1
            };
            tx.edit(t, key, Some(base + i)).unwrap();
            if mode == "cross" {
                tx.edit(&l.c, key, Some(base + i)).unwrap()
            }
        }
        probe::METRICS.take();
        probe::REGISTER.take();
        let start = Instant::now();
        let result = l.center.commit(&mut tx).unwrap();
        ns.push(start.elapsed().as_nanos());
        assert_eq!(
            result.changed,
            k as usize * if mode == "cross" { 2 } else { 1 }
        );
        let m = probe::METRICS.take();
        wait += m.wait;
        hold += m.hold;
        if let Some((at, d)) = probe::REGISTER.take() {
            reg += d.as_nanos();
            if mode == "paused" || (mode == "hot" && i % 16 != 15) {
                continue;
            }
            for (idx, s) in subs.iter_mut().enumerate() {
                let start = Instant::now();
                let update = rt.block_on(s.next()).unwrap();
                take += start.elapsed().as_nanos();
                if idx == 0 {
                    lag += at.elapsed().as_nanos();
                }
                batches += 1;
                match update {
                    Changes { keys, version } => {
                        assert_eq!(version, result.version);
                        delivered += keys.len();
                        let start = Instant::now();
                        for key in keys {
                            black_box(t.with_entry(&key, |v| v.copied()).unwrap());
                        }
                        work += start.elapsed().as_nanos();
                    }
                    ResyncRequired => {
                        over += 1;
                        scan(s)
                    }
                    Closed => panic!(),
                }
            }
            if let Some(s) = &mut extra {
                assert!(
                    matches!(rt.block_on(s.next()),Ok(Changes{version,..}) if version==result.version)
                );
            }
        }
    }
    let elapsed = wall.elapsed().as_nanos();
    let (rss, pss, ticks, threads, fd) = resources();
    let tasks = rt.metrics().num_alive_tasks();
    assert_eq!(tasks, 0);
    let reps = reps as u128;
    ns.sort_unstable();
    let p = |q: u128| ns[((reps * q).div_ceil(1000) - 1) as usize];
    let rate = reps * 1_000_000_000 / ns.iter().sum::<u128>();
    let consumed = batches.max(1) as u128;
    let first = (batches / count.max(1)).max(1) as u128;
    println!(
        "SUB,{r},{},{n},{k},{count},{mode},{cap},{reps},{rate},{},{},{},{},{},{},{},{},{},{},{},{},{batches},{delivered},{over},{rss},{pss},{},{threads},{fd},{tasks},{elapsed}",
        S::NAME,
        p(500),
        p(950),
        p(990),
        p(999),
        p(1000),
        wait / reps,
        hold / reps,
        reg / reps,
        take / consumed,
        lag / first,
        work / consumed,
        scans / (count + over).max(1) as u128,
        ticks - before.2
    );
}
fn contention(l: &Lab, n: u64, r: u64) {
    let mut sub = l.a.subscribe(NonZeroUsize::MIN).unwrap();
    let mut times = Vec::new();
    for i in 1..=10 {
        let mut tx = l.one(1, Some(900000000 + r * 10 + i));
        let b = Barrier::new(2);
        thread::scope(|scope| {
            let h = scope.spawn(|| {
                let mut once = true;
                sub.resync(|_, v| {
                    if once {
                        once = false;
                        b.wait();
                    }
                    black_box(v);
                    Ok(())
                })
                .unwrap()
            });
            b.wait();
            probe::METRICS.take();
            let start = Instant::now();
            l.center.commit(&mut tx).unwrap();
            times.push((start.elapsed().as_nanos(), probe::METRICS.take().wait));
            h.join().unwrap();
        });
    }
    times.sort_unstable();
    println!("BLOCK,{r},{n},{times:?}");
}
#[test]
#[ignore = "RS-T25 Release"]
fn matrix() {
    probe::TIMING.set(true);
    for n in [1000, 10000, 100000, 1000000] {
        let l = lab(n);
        for r in 0..4 {
            for count in [0, 1, 4, 16, 32] {
                trial(&l, &l.a, n, 1, count, "fast", r);
                trial(&l, &l.b, n, 1, count, "fast", r);
            }
            for k in [10, 100, 1000] {
                trial(&l, &l.a, n, k, 4, "fast", r);
                trial(&l, &l.b, n, k, 4, "fast", r);
                trial(&l, &l.a, n, k, 1, "cross", r);
            }
            trial(&l, &l.a, n, 1, 4, "hot", r);
            trial(&l, &l.a, n, 1, 16, "paused", r);
            if n == 1000 {
                trial(&l, &l.a, n, 1000, 1, "overflow", r);
            }
            contention(&l, n, r);
        }
    }
}
// Fresh process per capacity. Populate after the table has reached full size.
#[test]
#[ignore = "RSS delta"]
fn memory() {
    let cap: usize = std::env::var("CAP").unwrap().parse().unwrap();
    let count: usize = std::env::var("COUNT").unwrap().parse().unwrap();
    let l = lab(cap as u64);
    let before = resources();
    let mut subs = vec![];
    for _ in 0..count {
        let mut sub = l.a.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap();
        sub.resync(|_, _| Ok(())).unwrap();
        subs.push(sub);
    }
    let idle = resources();
    for key in 1..=cap as u64 {
        l.center.commit(&mut l.one(key, Some(2))).unwrap();
    }
    let full = resources();
    drop(subs);
    assert!(!l.center.instance.subscribers.active());
    println!(
        "MEM,{count},{cap},{},{},{},{},{},{},{},{}",
        before.0,
        before.1,
        idle.0,
        idle.1,
        full.0,
        full.1,
        resources().0,
        resources().1
    );
}
