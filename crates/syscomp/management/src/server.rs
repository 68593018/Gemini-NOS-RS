use crate::Configuration;
use crate::session::Session;

use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::{UnixListener, UnixStream},
    sync::{Semaphore, oneshot},
    task::JoinSet,
    time::timeout,
};

pub struct Queries {
    #[cfg(feature = "interface")]
    pub interface: nos_interface::Query,
    #[cfg(feature = "route")]
    pub route: nos_route::Query,
    #[cfg(feature = "forwarding")]
    pub forwarding: nos_forwarding::Query,
}
/// Share the same configuration handles among listeners.
pub struct Management {
    pub(crate) commands: nos_cli_spec::Registry<crate::cli::Action>,
    pub(crate) identity: String,
    pub(crate) config: Arc<Configuration>,
    pub(crate) queries: Queries,
    pub(crate) startup: PathBuf,
    pub(crate) disk: Arc<Semaphore>,
}
impl Management {
    pub fn new(config: Arc<Configuration>, queries: Queries, startup: PathBuf) -> Self {
        Self {
            commands: crate::cli::registry().expect("invalid static CLI registry"),
            identity: format!("Gemini NOS {}", env!("CARGO_PKG_VERSION")),
            config,
            queries,
            startup,
            disk: Arc::new(Semaphore::new(1)),
        }
    }

    /// Product-owned identification, independent of the management crate version.
    pub fn with_identity(mut self, identity: String) -> Self {
        self.identity = identity;
        self
    }
}

struct Endpoint {
    path: PathBuf,
    dev: u64,
    ino: u64,
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        if let Ok(m) = fs::symlink_metadata(&self.path)
            && m.file_type().is_socket()
            && (m.dev(), m.ino()) == (self.dev, self.ino)
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}
pub struct Server {
    listener: UnixListener,
    _endpoint: Endpoint,
    management: Arc<Management>,
    limit: usize,
}
impl Server {
    /// Use a private owner-only directory. Never unlink on bind failure.
    pub async fn bind(path: &Path, management: Arc<Management>, limit: usize) -> io::Result<Self> {
        if limit == 0 || limit > 64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "session limit must be 1..64",
            ));
        }
        let parent = fs::symlink_metadata(
            path.parent()
                .filter(|x| !x.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        if !parent.is_dir()
            || parent.mode() & 0o077 != 0
            || parent.uid() != fs::metadata("/proc/self")?.uid()
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "use a private owner directory (0700)",
            ));
        }
        if let Ok(m) = fs::symlink_metadata(path) {
            let reason = if !m.file_type().is_socket() {
                "existing non-socket"
            } else {
                match timeout(Duration::from_millis(200), UnixStream::connect(path)).await {
                    Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionRefused => {
                        "stale socket, inspect before removal"
                    }
                    _ => "active or inaccessible socket",
                }
            };
            return Err(io::Error::new(io::ErrorKind::AddrInUse, reason));
        }
        let listener = UnixListener::bind(path)?;
        let m = fs::symlink_metadata(path)?;
        let endpoint = Endpoint {
            path: path.to_owned(),
            dev: m.dev(),
            ino: m.ino(),
        };
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        Ok(Self {
            listener,
            _endpoint: endpoint,
            management,
            limit,
        })
    }
    pub async fn run(self, mut stop: oneshot::Receiver<()>) -> io::Result<()> {
        let mut sessions = JoinSet::new();
        loop {
            tokio::select! {
                biased;
                _ = &mut stop => break,
                _ = sessions.join_next(), if !sessions.is_empty() => {}
                connection = self.listener.accept() => {
                    let stream = match connection {
                        Ok((stream,_)) => stream,
                        Err(e) if matches!(e.kind(),io::ErrorKind::ConnectionAborted | io::ErrorKind::Interrupted) => continue,
                        Err(e) => return Err(e),
                    };
                    if sessions.len() < self.limit {
                        let manager = self.management.clone();
                        sessions.spawn(async move { Session::default().serve(stream, manager).await });
                    }
                }
            }
        }
        sessions.shutdown().await;
        // A cancelled session can leave spawn_blocking running. Its permit
        // stays inside the closure until the filesystem operation has ended.
        let _drained = self
            .management
            .disk
            .acquire()
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }
}

// Run under the server-only feature so no business doubles are required.
#[cfg(all(
    test,
    not(any(feature = "interface", feature = "route", feature = "forwarding"))
))]
mod tests {
    use super::*;
    #[test]
    fn protect_active_stale_and_replaced_paths() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let dir = std::env::temp_dir().join(format!("nos13-{}", std::process::id()));
                fs::create_dir(&dir).unwrap();
                fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
                let path = dir.join("cli.sock");
                let m = Arc::new(Management::new(
                    Arc::new(
                        Configuration::open(&dir.join("startup"), Default::default()).unwrap(),
                    ),
                    Queries {},
                    dir.join("startup"),
                ));
                fs::write(&path, "sentinel").unwrap();
                assert!(Server::bind(&path, m.clone(), 2).await.is_err());
                assert_eq!(fs::read_to_string(&path).unwrap(), "sentinel");
                fs::remove_file(&path).unwrap();
                let first = Server::bind(&path, m.clone(), 2).await.unwrap();
                assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
                assert!(Server::bind(&path, m.clone(), 2).await.is_err());
                fs::remove_file(&path).unwrap();
                fs::write(&path, "replacement").unwrap();
                drop(first);
                assert_eq!(fs::read_to_string(&path).unwrap(), "replacement");
                fs::remove_file(&path).unwrap();
                drop(UnixListener::bind(&path).unwrap());
                let err = Server::bind(&path, m.clone(), 2).await.err().unwrap();
                assert!(err.to_string().contains("stale") && path.exists());
                fs::remove_file(&path).unwrap();
                fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
                assert!(Server::bind(&path, m, 2).await.is_err());
                fs::remove_dir(dir).unwrap();
            });
    }

    #[test]
    fn shutdown_waits_for_disconnected_blocking_save() {
        use crate::transport::{self, Request};
        use nos_platform::{config::tables::ConfigTables, data::TableSpec};
        use std::sync::atomic::{AtomicBool, Ordering};
        static ENTERED: AtomicBool = AtomicBool::new(false);
        static RELEASE: AtomicBool = AtomicBool::new(false);
        #[derive(Clone, PartialEq, serde::Deserialize)]
        struct Gated(u32);
        impl serde::Serialize for Gated {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                ENTERED.store(true, Ordering::Release);
                let start = std::time::Instant::now();
                while !RELEASE.load(Ordering::Acquire) {
                    assert!(start.elapsed() < Duration::from_secs(10));
                    std::thread::sleep(Duration::from_millis(2));
                }
                s.serialize_u32(self.0)
            }
        }
        struct Ports;
        impl TableSpec for Ports {
            type Key = u32;
            type Entry = Gated;
            const NAME: &'static str = "test";
        }
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let dir = std::env::temp_dir().join(format!("nos-save27-{}", std::process::id()));
                fs::create_dir(&dir).unwrap();
                fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
                let mut b = ConfigTables::default();
                b.register_persistent::<Ports, _>(
                    std::collections::BTreeMap::from([(1, Gated(7))]),
                    |_, _| Ok(()),
                )
                .unwrap();
                let cfg = Configuration {
                    center: b.freeze().unwrap(),
                };
                let startup = dir.join("startup");
                let path = dir.join("socket");
                let m = Arc::new(Management::new(Arc::new(cfg), Queries {}, startup.clone()));
                let server = Server::bind(&path, m, 1).await.unwrap();
                let (tx, rx) = oneshot::channel();
                let job = tokio::spawn(server.run(rx));
                let mut s = UnixStream::connect(&path).await.unwrap();
                transport::write(
                    &mut s,
                    &Request {
                        id: 1,
                        command: "save".into(),
                    },
                    transport::REQUEST,
                )
                .await
                .unwrap();
                timeout(Duration::from_secs(5), async {
                    while !ENTERED.load(Ordering::Acquire) {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                })
                .await
                .unwrap();
                drop(s);
                tx.send(()).unwrap();
                tokio::time::sleep(Duration::from_millis(30)).await;
                assert!(!job.is_finished() && !startup.exists());
                RELEASE.store(true, Ordering::Release);
                job.await.unwrap().unwrap();
                assert!(startup.exists() && !path.exists());
                let mut b = ConfigTables::default();
                let token = b
                    .register_persistent::<Ports, _>(std::collections::BTreeMap::new(), |_, _| {
                        Ok(())
                    })
                    .unwrap();
                let cold = b.startup(&startup, |_| Ok(())).unwrap();
                assert_eq!(
                    cold.table(&token).unwrap().with_entry(&1, |v| v.unwrap().0),
                    Ok(7)
                );
                fs::remove_dir_all(dir).unwrap();
            });
    }
}
