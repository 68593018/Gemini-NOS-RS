use super::*;
use crate::{Configuration, running::error};
use std::collections::BTreeSet;
pub(super) async fn disk(m: &Management, save: bool) -> Output {
    let permit = m
        .disk
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| "startup file busy")?;
    let config = m.config.clone();
    let path = m.startup.clone();
    // Only the blocking filesystem operation leaves the session's async task.
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if save {
            config
                .center
                .save(&path)
                .map(|v| format!("Saved Running version={v}"))
                .map_err(|e| format!("save: {e:?}"))
        } else {
            std::fs::metadata(&path).map_err(|e| format!("startup: {e}"))?;
            Configuration::open(&path, Default::default())?
                .display()
                .map(|s| s.replacen("Running", "Startup", 1))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
impl Session {
    pub(super) fn config(&mut self, m: &Management, args: &[&str]) -> Output {
        let cfg = &m.config;
        let c = &cfg.center;
        match args {
            ["configure", "terminal"] => {
                if self.candidate.is_some() {
                    return Err("candidate already open".into());
                }
                let tx = c.begin();
                let base = cfg.version()?;
                self.base = base;
                self.candidate = Some(tx);
                Ok(format!("Candidate base={base}"))
            }
            ["show", "running-config"] => cfg.display(),
            ["show", "configuration", "history"] => c
                .with_running(|v| {
                    let h = v.history();
                    let mut lines = vec![format!(
                        "oldest={} current={} records={} keys={}",
                        h.oldest_target, h.current, h.records, h.keys
                    )];
                    for n in (h.oldest_target..h.current).rev() {
                        if let Some(info) = v.commit_info(n + 1) {
                            lines.push(format!(
                                "version={} tables={} changes={} time={:?}",
                                info.version, info.tables, info.changed, info.timestamp
                            ));
                        }
                    }
                    Ok(lines.join("\n"))
                })
                .map_err(error),
            ["show", "candidate-config"] | ["show", "configuration", "diff"] => {
                let tx = self.candidate.as_ref().ok_or("no candidate")?;
                c.with_running(|v| {
                    let desired = cfg.lines(v, Some(tx))?;
                    if args.len() == 2 {
                        return Ok(format!(
                            "Candidate version={}\n{}",
                            self.base,
                            desired.join("\n")
                        ));
                    }
                    let before: BTreeSet<_> = cfg.lines(v, None)?.into_iter().collect();
                    let after: BTreeSet<_> = desired.into_iter().collect();
                    let mut out = vec![format!(
                        "Running={} Candidate base={}",
                        v.version(),
                        self.base
                    )];
                    out.extend(before.difference(&after).map(|v| format!("- {v}")));
                    out.extend(after.difference(&before).map(|v| format!("+ {v}")));
                    Ok(out.join("\n"))
                })
                .map_err(error)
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
                let next = c.commit(tx).map_err(error)?;
                self.base = next.version;
                #[cfg(feature = "interface")]
                {
                    self.interface = None;
                }
                Ok(format!(
                    "Committed Running version={} (application asynchronous)",
                    next.version
                ))
            }
            ["rollback"] | ["rollback", _] | ["rollback", "to", _] => {
                if self.candidate.as_ref().is_some_and(|t| !t.is_empty()) {
                    return Err("abort edits before rollback".into());
                }
                let next = if let ["rollback", "to", v] = args {
                    c.rollback(v.parse().map_err(|_| "invalid version")?)
                } else {
                    let cli = args
                        .get(1)
                        .map(|s| s.parse().map_err(|_| "invalid version"))
                        .transpose()?;
                    let base = self.candidate.as_ref().map(|_| self.base);
                    if cli.zip(base).is_some_and(|(a, b)| a != b) {
                        return Err("Conflict: stale rollback".into());
                    }
                    c.rollback_previous(cli.or(base))
                }
                .map_err(error)?;
                self.base = next.version;
                #[cfg(feature = "interface")]
                {
                    self.interface = None;
                }
                Ok(format!(
                    "Rolled back Running version={} (application asynchronous)",
                    next.version
                ))
            }
            _ => Err("unknown command or arguments, use help".into()),
        }
    }
}
