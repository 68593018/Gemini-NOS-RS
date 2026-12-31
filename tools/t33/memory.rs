include!("../../../tools/t28/basic.rs");
use nos_platform::data::lock_ns33;
use std::{
    num::NonZeroUsize,
    ops::Bound::Unbounded,
    sync::{
        Barrier,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

macro_rules! test_table {
    ($new:path,$make:ident,$n:expr,$trial:expr,$size:expr) => {{
        let (mut w, r) = $new();
        let (n, size) = ($n, $size);
        for i in 0..n {
            w.upsert(key(i), $make(key(i), 1)).unwrap();
        }
        let scan = |mut record: Option<&mut Vec<(u64, u64)>>| {
            let mut after = None;
            let mut count = 0;
            loop {
                let start = Instant::now();
                let (rows, next) = if size == 0 {
                    let mut rows = Vec::new();
                    r.ordered()
                        .range((Unbounded, Unbounded), NonZeroUsize::MAX, |_, v| {
                            rows.push(v.clone())
                        })
                        .unwrap();
                    (rows, None)
                } else {
                    r.page(after, size).unwrap()
                };
                let elapsed = start.elapsed().as_nanos() as u64;
                let lock = lock_ns33();
                if let Some(times) = record.as_mut() {
                    times.push((elapsed, lock));
                }
                count += black_box(&rows).len();
                if next.is_none() {
                    break;
                }
                assert!(next > after);
                after = next;
            }
            assert_eq!(count, n as usize);
        };
        let mut times = Vec::with_capacity(n as usize / size.max(64) + 1);
        memory("before");
        let start_peak = peak();
        let start = Instant::now();
        scan(Some(&mut times));
        metric("scan", start.elapsed().as_nanos());
        metric("hwm_delta", peak().saturating_sub(start_peak));
        memory("after");
        for (read, lock) in times {
            println!("page,{read},{lock}");
        }
        if size != 0 {
            for (name, index) in [
                ("head", 0),
                ("mid", n / 2),
                ("tail", n.saturating_sub(size as u32)),
            ] {
                let a = index.checked_sub(1).map(key);
                for _ in 0..20 {
                    let t = Instant::now();
                    let result = r.page(a, size).unwrap();
                    metric(name, t.elapsed().as_nanos());
                    assert_eq!(result.0.len(), size.min((n - index) as usize));
                }
            }
        }
        if n == 10000 || n == 100000 {
            let done = AtomicBool::new(false);
            let gate = Barrier::new(5);
            thread::scope(|scope| {
                for _ in 0..4 {
                    scope.spawn(|| {
                        gate.wait();
                        loop {
                            scan(None);
                            if done.load(Ordering::Acquire) {
                                break;
                            }
                        }
                    });
                }
                gate.wait();
                thread::sleep(std::time::Duration::from_millis(1));
                for i in 0..128 {
                    let p = key(i * 691 % n);
                    let t = Instant::now();
                    w.upsert(p, $make(p, 2 + i)).unwrap();
                    metric("write", t.elapsed().as_nanos());
                    thread::sleep(std::time::Duration::from_micros(100));
                }
                done.store(true, Ordering::Release);
            });
        }
    }};
}

fn peak() -> u128 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|s| s.starts_with("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let n = args[2].parse::<u32>().unwrap();
    let size = args[4].parse::<usize>().unwrap();
    println!("case,{},{},{},{}", args[1], n, args[3], size);
    match args[1].as_str() {
        "rib" => test_table!(nos_route::create_rib, entry, n, args[3], size),
        "fib" => test_table!(nos_forwarding::create_fib, confirmed, n, args[3], size),
        _ => unreachable!(),
    }
}
