//! Single Linux router instance, scoped to the caller's network namespace.
mod args;
mod product;
use std::{env, process::ExitCode, time::Instant};
fn main() -> ExitCode {
    let start = Instant::now();
    let options = match args::Args::parse(env::args().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nos-router: {e}");
            return ExitCode::from(2);
        }
    };
    eprintln!("process={} pid={}", args::VERSION, std::process::id());
    let mut builder = if let Some(n) = options.workers {
        eprintln!("runtime=multi workers={n}");
        let mut builder = tokio::runtime::Builder::new_multi_thread();
        builder.worker_threads(n).thread_name("nos-runtime");
        builder
    } else {
        eprintln!("runtime=current workers=0");
        tokio::runtime::Builder::new_current_thread()
    };
    let result = builder
        .enable_all()
        .build()
        .map_err(|e| format!("runtime: {e}"))
        .and_then(|rt| {
            let result = rt.block_on(product::run(options, start));
            let drained = rt.block_on(drain(std::time::Duration::from_secs(5)));
            // Normal drop also waits for started blocking filesystem jobs.
            drop(rt);
            eprintln!("runtime_shutdown=complete");
            drained.and(result)
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nos-router: {e}");
            ExitCode::FAILURE
        }
    }
}

// A JoinHandle can wake its waiter before the scheduler releases the task.
// Check while the runtime is live so cancellation on drop cannot hide a leak.
async fn drain(limit: std::time::Duration) -> Result<(), String> {
    let metrics = tokio::runtime::Handle::current().metrics();
    let start = Instant::now();
    let joined = metrics.num_alive_tasks();
    let mut remaining = joined;
    while remaining != 0 && start.elapsed() < limit {
        tokio::task::yield_now().await;
        remaining = metrics.num_alive_tasks();
    }
    eprintln!(
        "post_join_tasks={joined} drain_ns={} remaining_tasks={remaining}",
        start.elapsed().as_nanos()
    );
    for i in 0..metrics.num_workers() {
        eprintln!(
            "scheduler_index={i} busy_ns={} parks={}",
            metrics.worker_total_busy_duration(i).as_nanos(),
            metrics.worker_park_count(i)
        );
    }
    if remaining != 0 {
        return Err(format!("{remaining} live tasks before runtime shutdown"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Arc, Barrier},
        task::{Context, Wake, Waker},
        time::Duration,
    };

    struct Gate(Barrier);
    impl Wake for Gate {
        fn wake(self: Arc<Self>) {
            self.0.wait();
            self.0.wait();
        }
    }

    #[test]
    fn join_precedes_scheduler_release() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .build()
            .unwrap();
        let gate = Arc::new(Gate(Barrier::new(2)));
        let (stop, rx) = tokio::sync::oneshot::channel();
        let mut job = Box::pin(rt.spawn(async { rx.await.unwrap() }));
        let waker = Waker::from(gate.clone());
        assert!(
            job.as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        stop.send(()).unwrap();
        gate.0.wait();
        // Hold the worker inside wake_join while the waiter consumes the result.
        rt.block_on(job).unwrap();
        let alive = rt.metrics().num_alive_tasks();
        gate.0.wait();
        assert_eq!(alive, 1);
        rt.block_on(drain(Duration::from_secs(1))).unwrap();
    }

    #[test]
    fn drain_rejects_live_task() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let task = rt.spawn(std::future::pending::<()>());
        assert!(rt.block_on(drain(Duration::from_millis(1))).is_err());
        task.abort();
        assert!(rt.block_on(task).unwrap_err().is_cancelled());
        rt.block_on(drain(Duration::ZERO)).unwrap();
    }
}
