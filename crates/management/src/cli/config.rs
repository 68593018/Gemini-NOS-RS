use super::*;
use nos_model::Running;
use nos_platform::config::{Config, Validate};
use std::collections::BTreeSet;

fn lines(value: &Running) -> Vec<String> {
    let mut rows = Vec::new();
    #[cfg(feature = "interface")]
    for (name, s) in &value.interfaces.0 {
        let base = format!("interface {name}");
        rows.push(base.clone());
        if let Some(admin) = s.admin {
            rows.push(format!(
                "{base} {}",
                if admin == nos_model::interface::Admin::Up {
                    "no shutdown"
                } else {
                    "shutdown"
                }
            ))
        }
        if let Some(mtu) = s.mtu {
            rows.push(format!("{base} mtu {mtu}"))
        }
        for a in &s.addresses {
            rows.push(format!("{base} ip address {}/{}", a.ip, a.length))
        }
    }
    #[cfg(feature = "route")]
    for r in &value.routes.0 {
        rows.push(format!(
            "ip route {}/{} {}",
            r.destination.network(),
            r.destination.length(),
            r.gateway
        ))
    }
    let _ = (&mut rows, value);
    rows
}
fn display(kind: &str, version: u64, value: &Running) -> String {
    format!("{kind} version={version}\n{}", lines(value).join("\n"))
}
pub(super) async fn disk(m: &Management, save: bool) -> Output {
    let permit = m
        .disk
        .clone()
        .try_acquire_owned()
        .map_err(|_| "startup file busy")?;
    let config = m.config.clone();
    let path = m.startup.clone();
    // Only the blocking filesystem operation leaves the session's async task.
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if save {
            config
                .save(&path)
                .map(|v| format!("Saved Running version={v}"))
                .map_err(|e| format!("save: {e:?}"))
        } else {
            let loaded =
                Config::<Running>::load(&path, None).map_err(|e| format!("startup: {e:?}"))?;
            let s = loaded.snapshot();
            Ok(display("Startup", s.version(), s.value()))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
impl Session {
    pub(super) fn config(&mut self, m: &Management, args: &[&str]) -> Output {
        let c = &m.config;
        match args {
            ["configure", "terminal"] => {
                if self.candidate.is_some() {
                    return Err("candidate already open".into());
                }
                let tx = c.begin();
                let base = tx.base_version();
                self.candidate = Some(tx);
                Ok(format!("Candidate base={base}"))
            }
            ["show", "running-config"] => {
                let s = c.snapshot();
                Ok(display("Running", s.version(), s.value()))
            }
            ["show", "candidate-config"] => {
                let tx = self.candidate.as_mut().ok_or("no candidate")?;
                Ok(display("Candidate", tx.base_version(), tx.edit()))
            }
            ["show", "configuration", "diff"] => {
                let tx = self.candidate.as_mut().ok_or("no candidate")?;
                let running = c.snapshot();
                let before: BTreeSet<_> = lines(running.value()).into_iter().collect();
                let after: BTreeSet<_> = lines(tx.edit()).into_iter().collect();
                let mut out = vec![format!(
                    "Running={} Candidate base={}",
                    running.version(),
                    tx.base_version()
                )];
                out.extend(before.difference(&after).map(|v| format!("- {v}")));
                out.extend(after.difference(&before).map(|v| format!("+ {v}")));
                Ok(out.join("\n"))
            }
            ["abort"] => {
                self.candidate.take().ok_or("no candidate")?;
                #[cfg(feature = "interface")]
                {
                    self.interface = None;
                }
                Ok("candidate discarded".into())
            }
            ["commit"] => {
                let tx = self.candidate.as_mut().ok_or("no candidate")?;
                tx.edit().validate()?;
                let mut history = m.previous.lock().map_err(|_| "history unavailable")?;
                let before = c.snapshot();
                if before.version() != tx.base_version() {
                    return Err("Conflict: abort and start from current Running".into());
                }
                let next = c
                    .commit(self.candidate.take().unwrap())
                    .map_err(|e| format!("commit: {e:?}"))?;
                *history = Some((next.version(), before));
                self.candidate = Some(c.begin());
                #[cfg(feature = "interface")]
                {
                    self.interface = None;
                }
                Ok(format!(
                    "Committed Running version={} (application asynchronous)",
                    next.version()
                ))
            }
            ["rollback"] | ["rollback", _] => {
                let mut history = m.previous.lock().map_err(|_| "history unavailable")?;
                let (expected, target) = history.as_ref().ok_or("no rollback snapshot")?;
                let version = c.snapshot().version();
                if version != *expected
                    || self
                        .candidate
                        .as_ref()
                        .is_some_and(|tx| tx.base_version() != version)
                    || args.get(1).is_some_and(|v| v.parse::<u64>() != Ok(version))
                {
                    return Err("Conflict: stale rollback".into());
                }
                if self
                    .candidate
                    .as_mut()
                    .is_some_and(|tx| tx.edit() != c.snapshot().value())
                {
                    return Err("abort edits before rollback".into());
                }
                let next = c.rollback(target).map_err(|e| format!("rollback: {e:?}"))?;
                *history = None;
                if self.candidate.is_some() {
                    self.candidate = Some(c.begin())
                }
                #[cfg(feature = "interface")]
                {
                    self.interface = None;
                }
                Ok(format!(
                    "Rolled back Running version={} (application asynchronous)",
                    next.version()
                ))
            }
            _ => Err("unknown command or arguments, use help".into()),
        }
    }
}
