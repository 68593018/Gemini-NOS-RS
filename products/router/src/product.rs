use crate::args::{Args, VERSION};
use nos_forwarding as forwarding;
use nos_interface as interface;
use nos_management::Configuration;
use nos_management::server::{Management, Queries, Server};
use nos_model_forwarding::FibTable;
use nos_model_interface::InterfaceTable;
use nos_model_route::RibTable;
use nos_platform::{
    config::tables::HistoryLimits,
    data::{Table, share_table},
    linux::{self, Events, Linux},
};
use nos_route as route;
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::{oneshot, watch},
    task::JoinHandle,
    time::sleep,
};

fn sockets() -> linux::Result<(Linux, Events)> {
    Ok((Linux::connect()?, Events::subscribe()?))
}

fn private_path(path: &Path) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("invalid path {path:?}"))?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let meta = fs::symlink_metadata(dir).map_err(|e| format!("directory {dir:?}: {e}"))?;
    if !meta.is_dir()
        || meta.mode() & 0o077 != 0
        || meta.uid() != fs::metadata("/proc/self").map_err(|e| e.to_string())?.uid()
    {
        return Err(format!("expected private owner directory (0700): {dir:?}"));
    }
    Ok(fs::canonicalize(dir).map_err(|e| e.to_string())?.join(name))
}

fn load(path: &Path, start: Instant) -> Result<(Arc<Configuration>, &'static str), String> {
    let source = match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => "file",
        Ok(_) => return Err(format!("Startup {path:?} must be a regular file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => "empty",
        Err(e) => return Err(format!("Startup {path:?}: {e}")),
    };
    fn limit(key: &str, default: usize) -> Result<usize, String> {
        match std::env::var(key) {
            Ok(v) => v.parse().map_err(|_| format!("invalid {key}")),
            Err(std::env::VarError::NotPresent) => Ok(default),
            Err(e) => Err(e.to_string()),
        }
    }
    let limits = HistoryLimits {
        records: limit("NOS_HISTORY_RECORDS", 128)?,
        keys: limit("NOS_HISTORY_KEYS", 10000)?,
    };
    let config =
        Configuration::product(path, limits).map_err(|e| format!("Startup {path:?}: {e}"))?;
    eprintln!(
        "running_us={} source={source} version={} history={limits:?}",
        start.elapsed().as_micros(),
        config.version()?
    );
    Ok((Arc::new(config), source))
}

fn environment(enable: bool) -> Result<(), String> {
    let status = fs::read_to_string("/proc/self/status").map_err(|e| e.to_string())?;
    let caps = status
        .lines()
        .find_map(|l| l.strip_prefix("CapEff:"))
        .and_then(|h| u64::from_str_radix(h.trim(), 16).ok())
        .unwrap_or(0);
    if caps & (1 << 12) == 0 {
        return Err("CAP_NET_ADMIN required".into());
    }
    if !linux::forwarding().map_err(|e| e.to_string())? {
        if !enable {
            return Err("IPv4 forwarding disabled, use --enable-forwarding".into());
        }
        linux::set_forwarding(true).map_err(|e| format!("enable IPv4 forwarding: {e}"))?;
        if !linux::forwarding().map_err(|e| e.to_string())? {
            return Err("IPv4 forwarding still disabled".into());
        }
    }
    Ok(())
}

async fn finish<E: std::fmt::Debug>(
    name: &str,
    stop: oneshot::Sender<()>,
    job: JoinHandle<Result<(), E>>,
) -> bool {
    let _ = stop.send(());
    match job.await {
        Ok(Ok(())) => {
            eprintln!("stopped {name}");
            true
        }
        result => {
            eprintln!("{name} failed: {result:?}");
            false
        }
    }
}

pub async fn run(args: Args, start: Instant) -> Result<(), String> {
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|e| e.to_string())?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|e| e.to_string())?;
    let startup = private_path(&args.startup)?;
    let socket = private_path(&args.socket)?;
    if startup == socket {
        return Err("startup and socket must differ".into());
    }
    let (config, source) = load(&startup, start)?;
    let version = config.version()?;
    let (iw, it) = share_table(Table::<InterfaceTable>::new());
    let (im, iq) = interface::Manager::new(
        config
            .interfaces
            .subscribe(256.try_into().unwrap())
            .map_err(|e| format!("Interface subscription: {e:?}"))?,
        iw,
        it.clone(),
        sockets,
    )
    .map_err(|e| format!("Interface: {e:?}"))?;
    let mut interfaces = iq.subscribe();
    let (_interface_source, inputs) = watch::channel(route::Input {
        table: it.clone(),
        status: iq.subscribe(),
    });
    let (rw, rt) = share_table(Table::<RibTable>::new());
    let (rm, rq) = route::Manager::new(
        config
            .routes
            .subscribe(256.try_into().unwrap())
            .map_err(|e| format!("Route subscription: {e:?}"))?,
        inputs,
        256.try_into().unwrap(),
        rw,
        rt.clone(),
    )
    .map_err(|e| format!("Route: {e:?}"))?;
    let mut routes = rq.subscribe();
    let (_route_source, inputs) = watch::channel(forwarding::Input {
        table: rt.clone(),
        status: rq.subscribe(),
    });
    let (fw, ft) = share_table(Table::<FibTable>::new());
    let (fm, fq) =
        forwarding::Manager::new(inputs, 256.try_into().unwrap(), fw, ft.clone(), sockets)
            .map_err(|e| format!("Forwarding: {e:?}"))?;
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let identity =
        format!("{VERSION} started_unix={epoch} startup={source} initial_version={version}");
    // Reserve the endpoint before any network side effects. Accept only after assembly.
    let management = Arc::new(
        Management::new(
            config.clone(),
            Queries {
                interface: iq,
                route: rq,
                forwarding: fq.clone(),
            },
            startup,
        )
        .with_identity(identity),
    );
    let server = Server::bind(&socket, management, 16)
        .await
        .map_err(|e| format!("Management {socket:?}: {e}"))?;
    environment(args.enable)?;
    let (is, ir) = oneshot::channel();
    let (rs, rr) = oneshot::channel();
    let (fsend, fr) = oneshot::channel();
    let (ms, mr) = oneshot::channel();
    let ij = tokio::spawn(im.run(ir));
    let rj = tokio::spawn(rm.run(rr));
    let fj = tokio::spawn(fm.run(fr));
    let mj = tokio::spawn(server.run(mr));
    eprintln!(
        "listening_us={} socket={socket:?} tasks={}",
        start.elapsed().as_micros(),
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks()
    );

    // Observe the initial revision only. No readiness claim for unresolved candidates.
    let (mut seen_interface, mut seen_rib, mut observing) = (false, false, true);
    let reason = loop {
        if ij.is_finished() || rj.is_finished() || fj.is_finished() || mj.is_finished() {
            break "unexpected task exit";
        }
        if observing {
            let i = interfaces.borrow_and_update().clone();
            let r = routes.snapshot();
            let f = fq.report();
            let ready = i.sync == interface::SyncState::Ready && i.version == Some(version);
            if ready && !seen_interface {
                eprintln!(
                    "interface_us={} version={version}",
                    start.elapsed().as_micros()
                );
                seen_interface = true;
            }
            let selected = ready
                && r.sync == route::Sync::Ready
                && r.config_version == Some(version)
                && it.version().ok() == r.interface_version
                && rt.version().ok() == Some(r.rib_version);
            if selected && !seen_rib {
                eprintln!(
                    "rib_us={} version={} rows={:?}",
                    start.elapsed().as_micros(),
                    r.rib_version,
                    rt.len().ok()
                );
                seen_rib = true;
            }
            if selected
                && f.state == forwarding::State::Ready
                && f.version == Some(r.rib_version)
                && f.withdrawals.is_empty()
                && f.applications
                    .values()
                    .all(|a| *a == forwarding::Application::Installed)
                && rt.len().ok() == Some(f.applications.len())
                && ft.len().ok() == Some(f.applications.len())
            {
                eprintln!(
                    "fib_us={} confirmed_rows={} rib_version={}",
                    start.elapsed().as_micros(),
                    f.applications.len(),
                    r.rib_version
                );
                observing = false;
            }
            if config.version().ok() != Some(version) || start.elapsed() > Duration::from_secs(30) {
                observing = false
            }
        }
        tokio::select! {
            _ = interrupt.recv() => break "SIGINT",
            _ = terminate.recv() => break "SIGTERM",
            _ = interfaces.changed(), if observing => {},
            _ = routes.changed(), if observing => {},
            _ = sleep(Duration::from_millis(if observing { 2 } else { 200 })) => {}
        }
    };
    eprintln!("shutdown reason={reason}");
    // Do not short circuit: a failed manager must not strand its dependencies.
    let mut clean = finish("Management", ms, mj).await;
    clean &= finish("Forwarding", fsend, fj).await;
    clean &= finish("Route", rs, rj).await;
    clean &= finish("Interface", is, ij).await;
    if !clean || reason == "unexpected task exit" {
        return Err(format!("task failure during {reason}"));
    }
    Ok(())
}
