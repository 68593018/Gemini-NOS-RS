use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
pub fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb88320 } else { 0 };
        }
    }
    !crc
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Create,
    Write,
    FileSync,
    Rename,
    DirectorySync,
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
    use crate::{config::tables::*, data::TableSpec};
    use serde::{Deserialize, Serialize};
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

    struct Model;
    impl TableSpec for Model {
        type Key = u8;
        type Entry = u32;
        const NAME: &'static str = "model";
    }
    struct Fixture {
        c: ConfigCenter,
        t: ConfigTable<Model>,
    }
    impl std::ops::Deref for Fixture {
        type Target = ConfigCenter;
        fn deref(&self) -> &ConfigCenter {
            &self.c
        }
    }
    fn open(path: Option<&Path>) -> Result<Fixture, StartupError<ConfigError>> {
        let mut b = ConfigTables::default();
        b.history_limits(HistoryLimits {
            records: 4,
            keys: 4,
        });
        let mut rows = std::collections::BTreeMap::new();
        if path.is_none() {
            rows.insert(0, 1);
        }
        let token =
            b.register_persistent::<Model, _>(rows, |_, v| {
                if v == Some(&0) { Err("zero") } else { Ok(()) }
            })
            .unwrap();
        let c = if let Some(path) = path {
            b.startup(path, |_| Ok(()))?
        } else {
            b.freeze().unwrap()
        };
        Ok(Fixture {
            t: c.table(&token).unwrap(),
            c,
        })
    }
    fn set(c: &Fixture, n: u32) {
        let mut tx = c.begin();
        tx.edit(&c.t, 0, Some(n)).unwrap();
        c.commit(&mut tx).unwrap();
    }
    fn check(path: &Path, version: u64, value: u32) {
        let c = open(Some(path)).unwrap();
        assert_eq!(
            c.with_running(|v| Ok((v.version(), v.with_entry(&c.t, &0, |s| s.copied())?)))
                .unwrap(),
            (version, Some(value))
        );
    }
    #[test]
    fn startup_default_save_commit_rollback_and_restart() {
        let dir = Dir::new();
        let path = dir.path();
        let c = open(Some(&path)).unwrap();
        assert_eq!(c.t.with_entry(&0, |s| s.copied()), Ok(None));
        set(&c, 2);
        assert!(!path.exists());
        assert_eq!(c.save(&path).unwrap(), 1);
        set(&c, 3);
        check(&path, 1, 2);
        assert_eq!(c.rollback(0).unwrap().version, 3);
        check(&path, 1, 2);
        let restarted = open(Some(&path)).unwrap();
        set(&restarted, 4);
        assert_eq!(restarted.save(&path).unwrap(), 2);
        check(&path, 2, 4);
    }
    #[test]
    fn reject_corruption_incompatible_invalid_and_handle_exhaustion() {
        assert_eq!(checksum(b"123456789"), 0xcbf43926);
        let dir = Dir::new();
        let path = dir.path();
        open(None).unwrap().save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let load = || open(Some(&path));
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
            body.extend(b"[\"model\",1]\n[0,");
            body.push(value);
            body.extend(b"]\n");
            body.extend(checksum(&body).to_le_bytes());
            fs::write(&path, body).unwrap();
        };
        write(3, b'1');
        assert!(matches!(load(), Err(StartupError::UnsupportedFormat(3))));
        write(2, b'?');
        assert!(matches!(load(), Err(StartupError::Json(_))));
        write(2, b'0');
        assert!(matches!(
            load(),
            Err(StartupError::Invalid(ConfigError::Invalid("zero")))
        ));
        write(2, b'1');
        let c = load().unwrap();
        assert!(matches!(
            {
                let mut t = c.begin();
                t.edit(&c.t, 0, Some(2)).unwrap();
                c.commit(&mut t)
            },
            Err(ConfigError::VersionExhausted)
        ));
        assert_eq!(c.with_running(|v| Ok(v.version())).unwrap(), u64::MAX);
    }

    #[test]
    fn every_save_stage_and_directory_uncertainty() {
        let dir = Dir::new();
        let path = dir.path();
        let c = open(None).unwrap();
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
        assert_eq!(c.with_running(|v| Ok(v.version())).unwrap(), 1);
    }

    #[test]
    fn lossy_serialization_never_replaces_startup() {
        #[derive(Clone, Serialize, Deserialize, PartialEq)]
        struct Lossy {
            #[serde(skip)]
            value: u32,
        }
        struct Table;
        impl TableSpec for Table {
            type Key = u8;
            type Entry = Lossy;
            const NAME: &'static str = "lossy";
        }
        let dir = Dir::new();
        let path = dir.path();
        let mut b = ConfigTables::default();
        b.register_persistent::<Table, _>(
            std::collections::BTreeMap::from([(0, Lossy { value: 1 })]),
            |_, _| Ok(()),
        )
        .unwrap();
        let c = b.freeze().unwrap();
        assert!(matches!(c.save(&path), Err(StartupError::LossyEncoding)));
        assert!(!path.exists());
    }

    #[test]
    fn overlapping_saves_choose_snapshot_under_save_lock() {
        let dir = Dir::new();
        let path = dir.path();
        let c = open(None).unwrap();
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
            let c = open(Some(&path)).unwrap();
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
        let c = open(None).unwrap();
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
