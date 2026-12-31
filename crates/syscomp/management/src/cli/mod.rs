mod config;
use crate::{server::Management, session::Session};
use nos_cli_spec::{
    Command,
    Mode::{self, *},
    Output, Param, Registry, Value,
};
#[derive(Clone, Copy)]
pub(crate) enum Base {
    Begin,
    Running,
    History,
    Candidate,
    Diff,
    Abort,
    Commit,
    Previous,
    Restore,
    Save,
    Startup,
    Help,
    Exit,
    Version,
    System,
}
const VERSION: Param = Param::Integer("version", 0, u64::MAX);
const COMMANDS: &[Command<Base>] = &[
    Command::new(
        Exec,
        &["configure", "terminal"],
        &[],
        "Begin candidate",
        Base::Begin,
    ),
    Command::new(
        Any,
        &["show", "running-config"],
        &[],
        "Current configuration",
        Base::Running,
    ),
    Command::new(
        Any,
        &["show", "configuration", "history"],
        &[],
        "Commit history",
        Base::History,
    ),
    Command::new(
        Config,
        &["show", "candidate-config"],
        &[],
        "Pending configuration",
        Base::Candidate,
    ),
    Command::new(
        Config,
        &["show", "configuration", "diff"],
        &[],
        "Compare with Running",
        Base::Diff,
    ),
    Command::new(Config, &["abort"], &[], "Discard edits", Base::Abort),
    Command::new(Config, &["commit"], &[], "Commit candidate", Base::Commit),
    Command::new(
        Any,
        &["rollback"],
        &[VERSION],
        "Undo previous commit with optional expected version",
        Base::Previous,
    )
    .optional(),
    Command::new(
        Any,
        &["rollback", "to"],
        &[VERSION],
        "Restore version",
        Base::Restore,
    ),
    Command::new(Any, &["save"], &[], "Save Running to Startup", Base::Save),
    Command::new(
        Any,
        &["show", "startup-config"],
        &[],
        "Read Startup",
        Base::Startup,
    ),
    Command::new(Any, &["help"], &[], "Available commands", Base::Help),
    Command::new(Any, &["?"], &[], "Available commands", Base::Help),
    Command::new(Any, &["exit"], &[], "Leave current mode", Base::Exit),
    Command::new(
        Any,
        &["show", "version"],
        &[],
        "Product identity",
        Base::Version,
    ),
    Command::new(
        Any,
        &["show", "system", "status"],
        &[],
        "Configuration and synchronization",
        Base::System,
    ),
];

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Base(Base),
    #[cfg(feature = "interface")]
    Interface(nos_interface::cli::Handler),
    #[cfg(feature = "route")]
    Route(nos_route::cli::Handler),
    #[cfg(feature = "forwarding")]
    Forwarding(nos_forwarding::cli::Handler),
}
pub(crate) fn registry() -> Result<Registry<Action>, String> {
    let mut r = Registry::default();
    r.register(COMMANDS, Action::Base)?;
    #[cfg(feature = "interface")]
    r.register(nos_interface::cli::COMMANDS, Action::Interface)?;
    #[cfg(feature = "route")]
    r.register(nos_route::cli::COMMANDS, Action::Route)?;
    #[cfg(feature = "forwarding")]
    r.register(nos_forwarding::cli::COMMANDS, Action::Forwarding)?;
    Ok(r)
}
impl Session {
    fn mode(&self) -> Mode {
        #[cfg(feature = "interface")]
        if self.interface.is_some() {
            return Interface;
        }
        if self.candidate.is_some() {
            Config
        } else {
            Exec
        }
    }
    pub async fn execute(
        &mut self,
        m: &Management,
        line: &str,
        ns: &mut u64,
        _frames: &mut crate::session::Frames<'_>,
    ) -> Output {
        if line.chars().any(|c| c.is_control() && c != '\t') {
            return Err("control character".into());
        }
        let mode = self.mode();
        let registry = &m.commands;
        if let Some(input) = line
            .strip_suffix('\t')
            .or_else(|| line.strip_suffix('?').filter(|s| s.ends_with(' ')))
        {
            return Ok(registry.complete(mode, input));
        }
        let words: Vec<_> = line.split_whitespace().collect();
        let command = registry.resolve(mode, &words)?;
        let (action, values) = command.validate(&words)?;
        let args = values.as_slice();
        match action {
            #[cfg(feature = "interface")]
            Action::Interface(h) => h.execute(
                &m.queries.interface,
                &m.config.interfaces,
                self.candidate.as_mut(),
                &mut self.interface,
                args,
                ns,
            ),
            #[cfg(feature = "route")]
            Action::Route(nos_route::cli::Handler::Show) if args.is_empty() => {
                _frames
                    .pages(ns, |after, size, ns| {
                        nos_route::cli::page(&m.queries.route, after, size, ns)
                    })
                    .await
            }
            #[cfg(feature = "route")]
            Action::Route(h) => h.execute(
                &m.queries.route,
                &m.config.routes,
                self.candidate.as_mut(),
                args,
                ns,
            ),
            #[cfg(feature = "forwarding")]
            Action::Forwarding(nos_forwarding::cli::Handler::Fib) if args.is_empty() => {
                _frames
                    .pages(ns, |after, size, ns| {
                        nos_forwarding::cli::page(&m.queries.forwarding, after, size, ns)
                    })
                    .await
            }
            #[cfg(feature = "forwarding")]
            Action::Forwarding(h) => h.execute(&m.queries.forwarding, args, ns),
            Action::Base(base) => match base {
                Base::Help => Ok(registry.help(mode)),
                Base::Exit => {
                    #[cfg(feature = "interface")]
                    if self.interface.take().is_some() {
                        return Ok("configuration mode".into());
                    }
                    if self.candidate.take().is_some() {
                        return Ok("candidate discarded".into());
                    }
                    self.close = true;
                    Ok("bye".into())
                }
                Base::Version => Ok(m.identity.clone()),
                Base::System => {
                    let mut lines = vec![
                        format!("Running version={}", m.config.version()?),
                        m.identity.clone(),
                    ];
                    #[cfg(feature = "interface")]
                    lines.push(nos_interface::cli::show(
                        &m.queries.interface,
                        None,
                        true,
                        ns,
                    )?);
                    #[cfg(feature = "route")]
                    lines.push(nos_route::cli::status(&m.queries.route, ns)?);
                    #[cfg(feature = "forwarding")]
                    lines.push(nos_forwarding::cli::status(&m.queries.forwarding, ns));
                    let _ = (&mut lines, ns, &m.queries);
                    Ok(lines.join("\n"))
                }

                Base::Save | Base::Startup => config::disk(m, matches!(base, Base::Save)).await,
                _ => self.config(m, base, args),
            },
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn selected_commands_only() {
        let r = super::registry().unwrap();
        let text = r.help(super::Exec);
        for (word, selected) in [
            ("interface", cfg!(feature = "interface")),
            ("route", cfg!(feature = "route")),
            ("fib", cfg!(feature = "forwarding")),
        ] {
            let prefix = if word == "interface" {
                "show "
            } else {
                "show ip "
            };
            assert_eq!(
                r.complete(super::Exec, prefix).lines().any(|s| s == word),
                selected
            );
            let words = format!("{prefix}{word}");
            assert_eq!(
                r.resolve(super::Exec, &words.split_whitespace().collect::<Vec<_>>())
                    .is_ok(),
                selected
            );
        }
        let words = ["rollback", "to"];
        let cmd = r.resolve(super::Exec, &words).unwrap();
        assert!(matches!(cmd.validate(&words),Err(e) if e.contains("expected version")));
        assert_eq!(text.contains("show interface"), cfg!(feature = "interface"));
        assert_eq!(text.contains("show ip route"), cfg!(feature = "route"));
        assert_eq!(text.contains("show ip fib"), cfg!(feature = "forwarding"));
    }
}
