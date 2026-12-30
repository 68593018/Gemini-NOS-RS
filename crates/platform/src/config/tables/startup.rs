//! One compact JSON header per table followed by exactly count JSON pairs.
//! The shared binary envelope covers names, counts, rows and version with CRC.
use super::*;
use crate::config::{
    StartupError as Error,
    persistence::{self, Stage},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    fs, io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};
#[cfg(test)]
thread_local! {pub(crate) static LOAD:std::cell::Cell<(u128,u128)>=const{std::cell::Cell::new((0,0))};}
const FORMAT: u32 = 2;
type Result<T> = std::result::Result<T, Error<ConfigError>>;
fn invalid(msg: &'static str) -> Error<ConfigError> {
    Error::Invalid(ConfigError::Invalid(msg))
}
fn line<T: DeserializeOwned>(input: &mut &[u8]) -> Result<T> {
    let i = input
        .iter()
        .position(|b| *b == b'\n')
        .ok_or(Error::Corrupt)?;
    let (bytes, rest) = input.split_at(i);
    *input = &rest[1..];
    serde_json::from_slice(bytes).map_err(Error::Json)
}
pub(super) trait Codec: Send + Sync {
    fn encode(&self, c: &ConfigCenter, out: &mut Vec<u8>) -> Result<()>;
    fn decode(
        &self,
        c: &ConfigCenter,
        input: &mut &[u8],
        count: usize,
        tx: &mut Candidate,
    ) -> Result<()>;
}
impl<S> Codec for Registration<S>
where
    S: TableSpec<
            Key: Serialize + DeserializeOwned + Clone + Eq + Hash + Send + Sync,
            Entry: Serialize + DeserializeOwned + Clone + PartialEq + Send + Sync,
        > + 'static,
{
    fn encode(&self, c: &ConfigCenter, out: &mut Vec<u8>) -> Result<()> {
        let t = c.table(self).map_err(|_| Error::Corrupt)?;
        let poison = |_| Error::Invalid(c.instance.fail(ConfigError::Poisoned));
        let count = t.reader.len().map_err(poison)?;
        serde_json::to_writer(&mut *out, &(S::NAME, count)).map_err(Error::Json)?;
        out.push(b'\n');
        let mut result = Ok(());
        t.reader
            .with_all(|k, v| {
                if result.is_err() {
                    return;
                }
                result = (|| {
                    let start = out.len();
                    serde_json::to_writer(&mut *out, &(k, v)).map_err(Error::Json)?;
                    let (key, value): (S::Key, S::Entry) =
                        serde_json::from_slice(&out[start..]).map_err(Error::Json)?;
                    if &key != k || &value != v {
                        return Err(Error::LossyEncoding);
                    }
                    (t.check)(&key, Some(&value))
                        .map_err(|e| Error::Invalid(ConfigError::Invalid(e)))?;
                    out.push(b'\n');
                    Ok(())
                })();
            })
            .map_err(poison)?;
        result
    }
    fn decode(
        &self,
        c: &ConfigCenter,
        input: &mut &[u8],
        count: usize,
        tx: &mut Candidate,
    ) -> Result<()> {
        let t = c.table(self).map_err(|_| Error::Corrupt)?;
        if t.reader
            .len()
            .map_err(|_| Error::Invalid(ConfigError::Poisoned))?
            != 0
        {
            return Err(invalid("startup requires empty storage"));
        }
        let mut slot = Pending::new(&t);
        let delta = slot.delta_mut::<S>();
        for _ in 0..count {
            let (key, value) = line::<(S::Key, S::Entry)>(input)?;
            (t.check)(&key, Some(&value)).map_err(|e| Error::Invalid(ConfigError::Invalid(e)))?;
            if delta
                .insert(
                    key,
                    Change {
                        original: None,
                        desired: Some(value),
                    },
                )
                .is_some()
            {
                return Err(invalid("duplicate key"));
            }
        }
        tx.len += count;
        tx.changes.insert(TypeId::of::<S>(), slot);
        Ok(())
    }
}

/// Only table binding and rule registration are available before recovery.
pub struct Startup<'a>(&'a mut ConfigCenter);
impl Startup<'_> {
    pub fn table<S: TableSpec + 'static>(
        &self,
        r: &Registration<S>,
    ) -> std::result::Result<ConfigTable<S>, ConfigError> {
        self.0.table(r).map_err(ConfigError::Directory)
    }
    pub fn add_validator(
        &mut self,
        rule: impl Fn(&Validation<'_>) -> std::result::Result<(), ConfigError> + Send + Sync + 'static,
    ) {
        self.0.rules.push(Box::new(rule))
    }
}
pub(super) type Codecs = BTreeMap<&'static str, Box<dyn Codec>>;
impl ConfigTables {
    /// Register serde capabilities without imposing serde on memory-only users.
    pub fn register_persistent<S, B>(
        &mut self,
        storage: B,
        check: Check<S>,
    ) -> std::result::Result<Registration<S>, ConfigError>
    where
        S: TableSpec<
                Key: Serialize + DeserializeOwned + Clone + Eq + Hash + Send + Sync,
                Entry: Serialize + DeserializeOwned + Clone + PartialEq + Send + Sync,
            > + 'static,
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        let r = self.register::<S, B>(storage, check)?;
        self.codecs.insert(
            S::NAME,
            Box::new(Registration::<S> {
                request: self.directory.require::<S>(),
                check,
                prepare: r.prepare,
            }),
        );
        Ok(r)
    }

    /// Cold start only. All stores must be empty. A missing file means version zero.
    pub fn startup(
        self,
        path: &Path,
        configure: impl FnOnce(&mut Startup<'_>) -> std::result::Result<(), ConfigError>,
    ) -> Result<ConfigCenter> {
        transaction::idle().map_err(Error::Invalid)?;
        let mut c = self.freeze().map_err(|_| invalid("directory"))?;
        c.complete()?;
        c.instance
            .initializing
            .store(true, std::sync::atomic::Ordering::Release);
        configure(&mut Startup(&mut c)).map_err(Error::Invalid)?;
        let bytes = match fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound && !path.is_symlink() => None,
            Err(e) => return Err(e.into()),
        };
        let (version, mut input) = match bytes.as_ref() {
            Some(bytes) => persistence::unpack(bytes, FORMAT)?,
            None => (0, &[][..]),
        };
        #[cfg(test)]
        let parse = std::time::Instant::now();
        let mut tx = c.begin();
        let mut remaining = c
            .codecs
            .iter()
            .map(|(&k, v)| (k, v))
            .collect::<BTreeMap<_, _>>();
        catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            if bytes.is_some() {
                while !input.is_empty() {
                    let (name, count): (String, usize) = line(&mut input)?;
                    let codec = remaining
                        .remove(name.as_str())
                        .ok_or_else(|| invalid("unknown or duplicate table"))?;
                    codec.decode(&c, &mut input, count, &mut tx)?;
                }
                if !remaining.is_empty() {
                    return Err(invalid("missing table"));
                }
            } else {
                for codec in remaining.values() {
                    codec.decode(&c, &mut input, 0, &mut tx)?;
                }
            }
            Ok(())
        }))
        .map_err(|_| Error::Invalid(c.instance.fail(ConfigError::Panicked)))??;
        drop(remaining);
        #[cfg(test)]
        let ns = parse.elapsed().as_nanos();
        c.restore(&tx, version).map_err(Error::Invalid)?;
        #[cfg(test)]
        LOAD.set((ns, transaction::validation_time()));
        c.instance
            .initializing
            .store(false, std::sync::atomic::Ordering::Release);
        Ok(c)
    }
}

impl ConfigCenter {
    fn complete(&self) -> Result<()> {
        if self.codecs.len() != self.table_count {
            return Err(invalid("memory-only table"));
        }
        Ok(())
    }
    /// Synchronous. One instance owns the destination. DirectorySync means visible
    /// replacement with uncertain durability.
    pub fn save(&self, path: &Path) -> Result<u64> {
        self.save_timed(path).map(|x| x.0)
    }
    /// Saved revision and time spent encoding within the transaction read scope.
    pub fn save_timed(&self, path: &Path) -> Result<(u64, std::time::Duration)> {
        self.write_snapshot(path, |_| Ok(()))
    }
    #[cfg(test)]
    pub(in crate::config) fn save_with(
        &self,
        path: &Path,
        before: impl FnMut(Stage) -> io::Result<()>,
    ) -> Result<u64> {
        self.write_snapshot(path, before).map(|x| x.0)
    }
    fn write_snapshot(
        &self,
        path: &Path,
        before: impl FnMut(Stage) -> io::Result<()>,
    ) -> Result<(u64, std::time::Duration)> {
        transaction::idle().map_err(Error::Invalid)?;
        self.complete()?;
        let _order = self.saves.lock().map_err(|_| Error::SavePoisoned)?;
        let (version, body, elapsed) = self
            .with_running(|view| {
                catch_unwind(AssertUnwindSafe(|| -> Result<_> {
                    let start = std::time::Instant::now();
                    let mut out = FORMAT.to_le_bytes().to_vec();
                    out.extend(view.version().to_le_bytes());
                    for codec in self.codecs.values() {
                        codec.encode(self, &mut out)?;
                    }
                    Ok((view.version(), out, start.elapsed()))
                }))
                .map_err(|_| self.instance.fail(ConfigError::Panicked))
            })
            .map_err(Error::Invalid)??;
        persistence::replace(path, body, before)?;
        Ok((version, elapsed))
    }
}
