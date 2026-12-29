pub mod core;
pub mod data;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::oneshot,
    task::JoinHandle,
};
pub type Result<T> = std::result::Result<T, String>;
pub type Job = (oneshot::Sender<()>, JoinHandle<Result<()>>);

#[derive(Default)]
pub struct Platform {
    pub data: data::Tables,
    config: BTreeSet<&'static str>,
    commands: BTreeSet<&'static str>,
}
impl Platform {
    pub fn declare(&mut self, key: &'static str, command: &'static str) -> Result<()> {
        if !self.config.insert(key) || !self.commands.insert(command) {
            return Err(format!("duplicate config/CLI: {key}"));
        }
        Ok(())
    }
    pub fn prepare(self) -> Result<data::Prepared> {
        let ready = self.data.prepare().map_err(|e| format!("prepare: {e:?}"))?;
        eprintln!("prepared config={:?} cli={:?}", self.config, self.commands);
        Ok(ready)
    }
}

pub fn check(point: &str) -> Result<()> {
    if std::env::var("LAB_FAIL").as_deref() == Ok(point) {
        return Err(format!("injected {point}"));
    }
    Ok(())
}

pub fn deadline() -> tokio::time::Instant {
    let ms = std::env::var("LAB_STOP_MS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(2000);
    tokio::time::Instant::now() + Duration::from_millis(ms.into())
}

pub async fn finish(
    name: &str,
    (stop, mut handle): Job,
    deadline: tokio::time::Instant,
) -> Result<()> {
    let sent = stop.send(()).is_ok();
    let Ok(result) = tokio::time::timeout_at(deadline, &mut handle).await else {
        eprintln!("timeout {name}, requesting abort");
        handle.abort();
        eprintln!("joined {name} {:?}", handle.await);
        return Err(format!("stop deadline exceeded: {name}"));
    };
    eprintln!("joined {name} {result:?}");
    match result {
        Ok(Ok(())) if sent => Ok(()),
        other => Err(format!("abnormal {name}: {other:?}")),
    }
}

pub struct Signals(tokio::signal::unix::Signal, tokio::signal::unix::Signal);
impl Signals {
    pub fn install() -> Result<Self> {
        Ok(Self(
            signal(SignalKind::interrupt()).map_err(|e| e.to_string())?,
            signal(SignalKind::terminate()).map_err(|e| e.to_string())?,
        ))
    }
    pub async fn wait(&mut self, failed: impl Fn() -> bool) -> Result<()> {
        eprintln!("ready");
        loop {
            if failed() {
                return Err("early task exit".into());
            }
            tokio::select! {
                _=self.0.recv()=>{eprintln!("SIGINT");break},
                _=self.1.recv()=>{eprintln!("SIGTERM");break},
                _=tokio::time::sleep(Duration::from_millis(20))=>{}
            }
        }
        Ok(())
    }
}
pub fn run(f: impl Future<Output = Result<()>>) -> Result<()> {
    let start = Instant::now();
    let mut builder = match std::env::args().nth(1).as_deref() {
        None | Some("current") => tokio::runtime::Builder::new_current_thread(),
        Some("multi-2") => {
            let mut b = tokio::runtime::Builder::new_multi_thread();
            b.worker_threads(2).thread_name("lab-worker");
            b
        }
        _ => return Err("expected current or multi-2".into()),
    };
    let rt = builder.enable_all().build().map_err(|e| e.to_string())?;
    eprintln!(
        "runtime={:?} schedulers={}",
        rt.handle().runtime_flavor(),
        rt.metrics().num_workers()
    );
    let result = rt.block_on(f);
    let drain = Instant::now();
    rt.block_on(async {
        while rt.metrics().num_alive_tasks() != 0 && drain.elapsed() < Duration::from_secs(5) {
            tokio::task::yield_now().await;
        }
    });
    let n = rt.metrics().num_alive_tasks();
    drop(rt);
    eprintln!(
        "shutdown remaining={n} total_us={}",
        start.elapsed().as_micros()
    );
    if n != 0 {
        return Err(format!("leaked {n} tasks"));
    }
    result
}
