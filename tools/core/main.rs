//! Linux release-only measurement harness. The Python driver validates and aggregates rows.
mod config;
mod stream;
mod tables;
use serde_json::{Value, json};
use std::{env, fs, time::Instant};

#[derive(Clone, Copy)]
struct Case {
    n: usize,
    batch: usize,
    subs: usize,
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let case = Case {
        n: args[2].parse().unwrap(),
        batch: args[3].parse().unwrap(),
        subs: args[4].parse().unwrap(),
    };
    assert!(case.n > 0 && case.batch > 0);
    let mode = &args[1];
    match &mode[..2] {
        "P1" | "P3" | "P4" => tables::run(mode, case),
        "P2" | "P5" | "P7" => stream::run(mode, case),
        "P6" => config::run(mode, case),
        _ => panic!("unknown scenario"),
    }
    // wait4 high-water RSS can include the Python launcher's pre-exec image.
    println!("{}", json!({"peak_kib":memory("VmHWM:")}));
}

fn rss() -> u64 {
    memory("VmRSS:")
}
fn memory(label: &str) -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|l| l.starts_with(label))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}
// Reuse each thread's file to bound sampling overhead. Linux schedstat
// accounts scheduler runtime in ns, with updates at scheduling boundaries.
fn cpu() -> u64 {
    use std::os::unix::fs::FileExt;
    thread_local! {
        static STAT:fs::File=fs::File::open("/proc/thread-self/schedstat").unwrap();
    }
    let mut buf = [0; 128];
    // Refresh Linux scheduler accounting even for sub-tick phases, outside wall timing.
    std::thread::yield_now();
    let len = STAT.with(|f| f.read_at(&mut buf, 0).unwrap());
    std::str::from_utf8(&buf[..len])
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}
fn ns(start: Instant) -> u64 {
    start.elapsed().as_nanos() as u64
}

fn emit(op: &str, count: usize, elapsed: u64, mut samples: Vec<u64>, mut extra: Value) {
    assert!(elapsed > 0);
    extra["op"] = json!(op);
    extra["items"] = json!(count);
    extra["elapsed_ns"] = json!(elapsed);
    extra["rate_s"] = json!(count as f64 * 1e9 / elapsed as f64);
    extra["rss_kib"] = json!(rss());
    extra["samples"] = json!(samples.len());
    if !samples.is_empty() {
        samples.sort_unstable();
        for (name, q) in [
            ("p50", 500),
            ("p95", 950),
            ("p99", 990),
            ("p999", 999),
            ("max", 1000),
        ] {
            extra[name] = json!(samples[(samples.len() * q).div_ceil(1000) - 1]);
        }
        // Lossless run-length histogram for independent percentile checks.
        if let Ok(path) = env::var("CORE_HIST") {
            use std::io::Write;
            let mut out = std::io::BufWriter::new(
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .unwrap(),
            );
            for group in samples.chunk_by(|a, b| a == b) {
                writeln!(out, "{op},{},{}", group[0], group.len()).unwrap();
            }
            out.flush().unwrap();
        }
    }
    println!("{extra}");
}
