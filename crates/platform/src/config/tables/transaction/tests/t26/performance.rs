use super::*;
use std::time::Instant;

#[derive(Default)]
struct Samples {
    ns: Vec<u128>,
    wait: u128,
    hold: u128,
    hist: u128,
    evict: u128,
    notify: u128,
}
impl Samples {
    fn measure(&mut self, f: impl FnOnce() -> Result<CommitResult>) -> Result<CommitResult> {
        probe::METRICS.take();
        probe::HISTORY.take();
        probe::EVICT.take();
        probe::REGISTER.take();
        let now = Instant::now();
        let r = f();
        self.ns.push(now.elapsed().as_nanos());
        let m = probe::METRICS.take();
        self.wait += m.wait;
        self.hold += m.hold;
        self.hist += probe::HISTORY.take();
        self.evict += probe::EVICT.take();
        self.notify += probe::REGISTER.take().map_or(0, |x| x.1.as_nanos());
        r
    }
    fn emit(mut self, label: &str, op: &str) {
        self.ns.sort_unstable();
        let len = self.ns.len();
        let p = |x: usize| self.ns[(x * len).div_ceil(1000) - 1];
        let n = len as u128;
        println!(
            "BENCH,{label},{op},{len},{},{},{},{},{},{},{},{},{},{},{}",
            p(500),
            p(950),
            p(990),
            p(999),
            p(1000),
            n * 1_000_000_000 / self.ns.iter().sum::<u128>(),
            self.wait / n,
            self.hold / n,
            self.hist / n,
            self.evict / n,
            self.notify / n
        );
    }
}
fn bench<T: Storage<Key = u64, Entry = u64> + Send + Sync + 'static>(
    storage: T,
    n: u64,
    backend: &str,
) {
    let mut b = ConfigTables::default();
    let a = b.register::<A, _>(storage, model).unwrap();
    let t = b.register::<B, _>(BTreeMap::new(), model).unwrap();
    let c = b.freeze().unwrap();
    let a = c.table(&a).unwrap();
    let t = c.table(&t).unwrap();
    let mut x = n + 10;
    for (limit, subs, cross) in [
        (0, 0, false),
        (8192, 0, false),
        (4, 1, false),
        (4, 4, true),
        (4, 16, true),
    ] {
        let mut consumers: Vec<_> = (0..subs)
            .map(|_| {
                let mut sub = a.subscribe(NonZeroUsize::new(1024).unwrap()).unwrap();
                sub.resync(|_, _| Ok(())).unwrap();
                sub
            })
            .collect();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        for k in [1, 10, 100, 1000] {
            if cross && k == 1 {
                continue;
            }
            let label = format!("{backend},{n},{k},{limit},{subs},{cross}");
            c.instance.state.write().unwrap().history = History::new(HistoryLimits {
                records: limit,
                keys: limit * k as usize,
            });
            let mut commit = Samples::default();
            let mut rollback = Samples::default();
            for i in 0..(12000 / k).clamp(32, 1200) {
                let mut tx = c.begin();
                x += 1;
                for j in 0..k {
                    let key = ((i * k + j) * 7919) % n + 1;
                    if cross && j % 2 == 1 {
                        tx.edit(&t, key, Some(x)).unwrap()
                    } else {
                        tx.edit(&a, key, Some(x)).unwrap()
                    }
                }
                let result = commit.measure(|| c.commit(&mut tx)).unwrap();
                assert_eq!(result.changed, k as usize);
                for s in &mut consumers {
                    rt.block_on(s.next()).unwrap();
                }
                if limit != 0 {
                    assert_eq!(
                        rollback
                            .measure(|| c.rollback(result.version - 1))
                            .unwrap()
                            .changed,
                        k as usize
                    );
                    for s in &mut consumers {
                        rt.block_on(s.next()).unwrap();
                    }
                }
            }
            commit.emit(&label, "commit");
            if limit != 0 {
                rollback.emit(&label, "rollback");
            }
        }
    }
}
#[test]
#[ignore = "release measurements"]
fn timings26() {
    probe::TIMING.set(true);
    for n in [1000, 10000, 100000, 1000000] {
        let rows = (1..=n).map(|k| (k, 1));
        bench(rows.clone().collect::<HashMap<_, _>>(), n, "hash");
        bench(rows.collect::<BTreeMap<_, _>>(), n, "tree");
    }
    let l = open(&path("multi-bench"), 4, 16).unwrap();
    let mut merge = Samples::default();
    let mut noop = Samples::default();
    let mut gap = Samples::default();
    for i in 1..=1000 {
        let start = l.set(Some(i)).version;
        l.set(Some(i + 1));
        l.set(Some(i + 2));
        l.set(Some(i + 3));
        assert_eq!(merge.measure(|| l.c.rollback(start)).unwrap().changed, 4);
        assert_eq!(noop.measure(|| l.c.rollback(start)).unwrap().changed, 0);
        assert_eq!(
            gap.measure(|| l.c.rollback(start - 1)),
            Err(ConfigError::HistoryUnavailable)
        );
    }
    for (s, op) in [(merge, "merge"), (noop, "noop"), (gap, "gap")] {
        s.emit("both,2,4,4,0,true", op);
    }
}

fn memory() -> [u64; 3] {
    let mem = fs::read_to_string("/proc/self/smaps_rollup").unwrap()
        + &fs::read_to_string("/proc/self/status").unwrap();
    ["Rss:", "Pss:", "VmHWM:"].map(|name| {
        mem.lines()
            .find(|s| s.starts_with(name))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    })
}
#[test]
#[ignore = "release file costs"]
fn disk26() {
    let n: u64 = std::env::var("ROWS").unwrap().parse().unwrap();
    let file = path("disk");
    let mut b = ConfigTables::default();
    let a = b
        .register_persistent::<A, _>((1..=n).map(|k| (k, 1)).collect::<HashMap<_, _>>(), model)
        .unwrap();
    let _other = b
        .register_persistent::<B, _>(BTreeMap::new(), model)
        .unwrap();
    let c = b.freeze().unwrap();
    let a = c.table(&a).unwrap();
    let before = memory();
    let mut times = vec![];
    let mut peak = [0; 3];
    probe::TIMING.set(true);
    probe::METRICS.take();
    let start = Instant::now();
    c.save_with(&file, |step| {
        times.push(start.elapsed().as_nanos());
        if step == Stage::Rename {
            peak = memory();
        }
        Ok(())
    })
    .unwrap();
    let save = start.elapsed().as_nanos();
    let encode = probe::METRICS.take().hold;
    let size = fs::metadata(&file).unwrap().len();
    let start = Instant::now();
    let fresh = open(&file, 0, 0).unwrap();
    let load = start.elapsed().as_nanos();
    assert_eq!(fresh.a.reader.len().unwrap(), n as usize);
    let loaded = memory();
    let (parse, validate) = startup::LOAD.take();
    drop(fresh);
    let mut writer = Samples::default();
    let mut seq = 1;
    let mut max_wait = 0;
    thread::scope(|scope| {
        let save_job = scope.spawn(|| c.save(&file).unwrap());
        while !save_job.is_finished() {
            seq += 1;
            let mut tx = c.begin();
            let now = Instant::now();
            probe::METRICS.take();
            tx.edit(&a, 1, Some(seq)).unwrap();
            let prep = now.elapsed().as_nanos();
            let edit_wait = probe::METRICS.take().wait;
            writer.measure(|| c.commit(&mut tx)).unwrap();
            *writer.ns.last_mut().unwrap() += prep;
            max_wait = max_wait.max(edit_wait);
        }
        save_job.join().unwrap();
    });
    if !writer.ns.is_empty() {
        writer.emit(&format!("hash,{n},1,0,0,false"), "save_writer");
    }
    println!(
        "DISK,{n},{size},{encode},{},{},{save},{parse},{validate},{load},{max_wait},{},{},{},{},{},{},{},{},{}",
        times[2] - times[1],
        times[3] - times[2],
        before[0],
        before[1],
        before[2],
        peak[0],
        peak[1],
        peak[2],
        loaded[0],
        loaded[1],
        loaded[2]
    );

    fs::remove_file(file).unwrap();
}
