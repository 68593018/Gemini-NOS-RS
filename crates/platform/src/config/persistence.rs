use super::{Config, Validate};
use serde::{Serialize, de::DeserializeOwned};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FORMAT: u32 = 1;

#[derive(Debug)]
pub enum StartupError<E> {
    Io(io::Error),
    Invalid(E),
    Corrupt,
    UnsupportedFormat(u32),
    Json(serde_json::Error),
    LossyEncoding,
    SavePoisoned,
    /// Rename succeeded. The new file is visible but crash durability is unknown.
    DirectorySync(io::Error),
}

impl<E> From<io::Error> for StartupError<E> {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

// CRC-32/ISO-HDLC over the exact bytes, including both version fields.
pub(super) fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb88320 } else { 0 };
        }
    }
    !crc
}

/// Time spent inside each step of one Startup load.
#[derive(Default, Debug)]
pub struct LoadTimes {
    pub read: Duration,
    pub integrity: Duration,
    pub decode: Duration,
    pub validate: Duration,
}

impl<C: Validate + DeserializeOwned> Config<C> {
    /// Recover and validate Startup. Only an absent file permits the explicit default.
    pub fn load(path: &Path, default: Option<C>) -> Result<Self, StartupError<C::Error>> {
        Self::load_timed(path, default).map(|(center, _)| center)
    }

    /// Same validation and file format as load, without a second read or decode.
    pub fn load_timed(
        path: &Path,
        default: Option<C>,
    ) -> Result<(Self, LoadTimes), StartupError<C::Error>> {
        let start = Instant::now();
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound && !path.is_symlink() => {
                let read = start.elapsed();
                let validation = Instant::now();
                let center = Self::new(default.ok_or(e)?).map_err(StartupError::Invalid)?;
                return Ok((
                    center,
                    LoadTimes {
                        read,
                        validate: validation.elapsed(),
                        ..Default::default()
                    },
                ));
            }
            Err(e) => return Err(e.into()),
        };
        let read = start.elapsed();
        let check = Instant::now();
        let (version, payload) = unpack(&bytes, FORMAT)?;
        let integrity = check.elapsed();
        let decoding = Instant::now();
        let value = serde_json::from_slice(payload).map_err(StartupError::Json)?;
        let decode = decoding.elapsed();
        let validation = Instant::now();
        let center = Self::at_version(value, version).map_err(StartupError::Invalid)?;
        Ok((
            center,
            LoadTimes {
                read,
                integrity,
                decode,
                validate: validation.elapsed(),
            },
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Create,
    Write,
    FileSync,
    Rename,
    DirectorySync,
}

impl<C: Validate + Serialize + DeserializeOwned + PartialEq> Config<C> {
    /// Blocking Linux file replacement. Assign one center to each destination.
    /// Saves serialize before selecting Running. Returns the saved version.
    pub fn save(&self, path: &Path) -> Result<u64, StartupError<C::Error>> {
        self.save_with(path, |_| Ok(()))
    }

    fn save_with(
        &self,
        path: &Path,
        before: impl FnMut(Stage) -> io::Result<()>,
    ) -> Result<u64, StartupError<C::Error>> {
        let _order = self.saves.lock().map_err(|_| StartupError::SavePoisoned)?;
        let snapshot = self.snapshot();
        let mut body = FORMAT.to_le_bytes().to_vec();
        body.extend(snapshot.version.to_le_bytes());
        serde_json::to_writer(&mut body, snapshot.value()).map_err(StartupError::Json)?;
        // Reject e.g. skipped fields or non-finite floats before replacing Startup.
        let decoded: C = serde_json::from_slice(&body[12..]).map_err(StartupError::Json)?;
        decoded.validate().map_err(StartupError::Invalid)?;
        if &decoded != snapshot.value() {
            return Err(StartupError::LossyEncoding);
        }
        replace(path, body, before)?;
        Ok(snapshot.version)
    }
}

pub(super) fn unpack<E>(bytes: &[u8], expected: u32) -> Result<(u64, &[u8]), StartupError<E>> {
    if bytes.len() < 16 {
        return Err(StartupError::Corrupt);
    }
    let (body, trailer) = bytes.split_at(bytes.len() - 4);
    if checksum(body).to_le_bytes() != trailer {
        return Err(StartupError::Corrupt);
    }
    let format = u32::from_le_bytes(body[..4].try_into().unwrap());
    if format != expected {
        return Err(StartupError::UnsupportedFormat(format));
    }
    let version = u64::from_le_bytes(body[4..12].try_into().unwrap());
    Ok((version, &body[12..]))
}
pub(super) fn replace<E>(
    path: &Path,
    mut body: Vec<u8>,
    mut before: impl FnMut(Stage) -> io::Result<()>,
) -> Result<(), StartupError<E>> {
    body.extend(checksum(&body).to_le_bytes());

    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let directory = File::open(parent)?;
    before(Stage::Create)?;
    let (mut temp, mut file) = Temp::create(parent, path)?;
    before(Stage::Write)?;
    file.write_all(&body)?;
    before(Stage::FileSync)?;
    file.sync_all()?;
    drop(file);
    before(Stage::Rename)?;
    fs::rename(&temp.path, path)?;
    temp.renamed = true;
    before(Stage::DirectorySync)
        .and_then(|_| directory.sync_all())
        .map_err(StartupError::DirectorySync)?;
    Ok(())
}
// Never truncate or adopt an existing temporary file, even after PID reuse.
struct Temp {
    path: PathBuf,
    renamed: bool,
}

impl Temp {
    fn create(parent: &Path, target: &Path) -> io::Result<(Self, File)> {
        for i in 0u64.. {
            let name = parent.join(format!(".nos-startup-{}-{i}", std::process::id()));
            if name.file_name() == target.file_name() {
                continue;
            }
            let mut options = OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            match options.open(&name) {
                Ok(file) => {
                    return Ok((
                        Self {
                            path: name,
                            renamed: false,
                        },
                        file,
                    ));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        if !self.renamed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CommitError;
    use serde::Deserialize;
    use std::sync::Barrier;
    use std::{env, process, thread, time};

    struct Dir(PathBuf);
    impl Dir {
        fn new() -> Self {
            // Concurrent tests can observe the same SystemTime tick.
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
            let id = time::SystemTime::now()
                .duration_since(time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path =
                env::temp_dir().join(format!("nos-config-{}-{id}-{sequence}", process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> PathBuf {
            self.0.join("startup")
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct Model(u32);

    impl Validate for Model {
        type Error = &'static str;
        fn validate(&self) -> Result<(), Self::Error> {
            if self.0 == 0 { Err("zero") } else { Ok(()) }
        }
    }
    type Center = Config<Model>;

    fn set(c: &Center, n: u32) {
        let mut tx = c.begin();
        tx.edit().0 = n;
        c.commit(tx).unwrap();
    }
    fn check(path: &Path, version: u64, value: u32) {
        let restored = Center::load(path, None).unwrap().snapshot();
        assert_eq!((restored.version(), restored.value().0), (version, value));
    }

    #[test]
    fn startup_default_save_commit_rollback_and_restart() {
        let dir = Dir::new();
        let path = dir.path();
        assert!(
            matches!(Center::load(&path,None),Err(StartupError::Io(e)) if e.kind()==io::ErrorKind::NotFound)
        );
        assert!(matches!(
            Center::load(&path, Some(Model(0))),
            Err(StartupError::Invalid("zero"))
        ));
        let c = Center::load(&path, Some(Model(1))).unwrap();
        let first = c.snapshot();
        assert_eq!(first.version(), 0);
        set(&c, 2);
        assert!(!path.exists());
        assert_eq!(c.save(&path).unwrap(), 1);
        assert_eq!(c.snapshot().version(), 1);
        set(&c, 3);
        check(&path, 1, 2);
        assert_eq!(c.rollback(&first).unwrap().version(), 3);
        check(&path, 1, 2);
        drop(c);
        let restarted = Center::load(&path, Some(Model(9))).unwrap();
        set(&restarted, 4);
        assert_eq!(restarted.save(&path).unwrap(), 2);
        check(&path, 2, 4);
    }

    #[test]
    fn reject_corruption_incompatible_invalid_and_handle_exhaustion() {
        assert_eq!(checksum(b"123456789"), 0xcbf43926);
        let dir = Dir::new();
        let path = dir.path();
        Center::new(Model(1)).unwrap().save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let load = || Center::load(&path, Some(Model(9)));
        for i in 0..original.len() {
            let mut bad = original.clone();
            bad[i] ^= 1;
            fs::write(&path, bad).unwrap();
            assert!(matches!(load(), Err(StartupError::Corrupt)));
        }
        for len in 0..original.len() {
            fs::write(&path, &original[..len]).unwrap();
            assert!(matches!(load(), Err(StartupError::Corrupt)));
        }
        let write = |format: u32, value: u8| {
            let mut body = format.to_le_bytes().to_vec();
            body.extend(u64::MAX.to_le_bytes());
            body.push(value);
            body.extend(checksum(&body).to_le_bytes());
            fs::write(&path, body).unwrap();
        };
        write(2, b'1');
        assert!(matches!(load(), Err(StartupError::UnsupportedFormat(2))));
        write(1, b'?');
        assert!(matches!(load(), Err(StartupError::Json(_))));
        write(1, b'0');
        assert!(matches!(load(), Err(StartupError::Invalid("zero"))));
        write(1, b'1');
        let c = load().unwrap();
        assert!(matches!(
            c.commit(c.begin()),
            Err(CommitError::VersionExhausted)
        ));
        assert_eq!(c.snapshot().version(), u64::MAX);
    }

    #[test]
    fn every_save_stage_and_directory_uncertainty() {
        let dir = Dir::new();
        let path = dir.path();
        let c = Center::new(Model(1)).unwrap();
        c.save(&path).unwrap();
        let old = fs::read(&path).unwrap();
        set(&c, 2);
        for fail in [
            Stage::Create,
            Stage::Write,
            Stage::FileSync,
            Stage::Rename,
            Stage::DirectorySync,
        ] {
            let result = c.save_with(&path, |stage| {
                if stage == fail {
                    Err(io::Error::other("injected"))
                } else {
                    Ok(())
                }
            });
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
            if fail == Stage::DirectorySync {
                assert!(matches!(result, Err(StartupError::DirectorySync(_))));
                check(&path, 1, 2);
            } else {
                assert!(matches!(result, Err(StartupError::Io(_))));
                assert_eq!(fs::read(&path).unwrap(), old);
                check(&path, 0, 1);
            }
        }
        assert!(matches!(c.save(&dir.0), Err(StartupError::Io(_))));
        assert_eq!(c.snapshot().version(), 1);
    }

    #[test]
    fn lossy_serialization_never_replaces_startup() {
        #[derive(Serialize, Deserialize, PartialEq)]
        struct Lossy {
            #[serde(skip)]
            value: u32,
        }
        impl Validate for Lossy {
            type Error = ();
            fn validate(&self) -> Result<(), ()> {
                Ok(())
            }
        }
        let dir = Dir::new();
        let path = dir.path();
        let c = Config::new(Lossy { value: 1 }).unwrap();
        assert!(matches!(c.save(&path), Err(StartupError::LossyEncoding)));
        assert!(!path.exists());
    }

    #[test]
    fn overlapping_saves_choose_snapshot_under_save_lock() {
        let dir = Dir::new();
        let path = dir.path();
        let c = Center::new(Model(1)).unwrap();
        let gate = Barrier::new(2);
        thread::scope(|scope| {
            let first = scope.spawn(|| {
                c.save_with(&path, |stage| {
                    if stage == Stage::Rename {
                        gate.wait();
                        gate.wait();
                    }
                    Ok(())
                })
                .unwrap()
            });
            gate.wait();
            assert!(matches!(
                c.saves.try_lock(),
                Err(std::sync::TryLockError::WouldBlock)
            ));
            set(&c, 2);
            let second = scope.spawn(|| {
                gate.wait();
                c.save_with(&path, |stage| {
                    if stage == Stage::Create {
                        check(&path, 0, 1);
                    }
                    Ok(())
                })
                .unwrap()
            });
            assert_eq!(first.join().unwrap(), 0);
            assert_eq!(second.join().unwrap(), 1);
        });
        check(&path, 1, 2);
    }

    #[test]
    fn process_exit_before_rename_leaves_only_untrusted_temp() {
        const CHILD: &str = "NOS_T5_CHILD_DIR";
        if let Some(dir) = env::var_os(CHILD) {
            let path = PathBuf::from(dir).join("startup");
            let c = Center::load(&path, None).unwrap();
            set(&c, 2);
            c.save_with(&path, |stage| {
                if stage == Stage::Rename {
                    process::exit(77);
                }
                Ok(())
            })
            .unwrap();
            panic!("exit hook not reached");
        }
        let dir = Dir::new();
        let path = dir.path();
        let c = Center::new(Model(1)).unwrap();
        c.save(&path).unwrap();
        let status = process::Command::new(env::current_exe().unwrap())
            .arg("process_exit_before_rename_leaves_only_untrusted_temp")
            .env(CHILD, &dir.0)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(77));
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
        check(&path, 0, 1);
        let stale = dir.0.join(format!(".nos-startup-{}-0", process::id()));
        fs::write(&stale, b"stale").unwrap();
        set(&c, 3);
        c.save(&path).unwrap();
        assert_eq!(fs::read(stale).unwrap(), b"stale");
        check(&path, 1, 3);
    }
}
