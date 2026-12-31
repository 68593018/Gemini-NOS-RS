use crate::Query;
use crate::{Application, Report};
use nos_cli_spec::{Command, Mode::*, Output, Param, Value, timed};
use nos_model_forwarding::Confirmed;
use nos_model_route::Prefix;
use nos_route::cli as path;
#[derive(Clone, Copy)]
pub enum Handler {
    Fib,
    Report,
}
pub const COMMANDS: &[Command<Handler>] = &[
    Command::new(
        Any,
        &["show", "ip", "fib"],
        &[Param::Prefix],
        "Confirmed IPv4 routes",
        Handler::Fib,
    )
    .optional(),
    Command::new(
        Any,
        &["show", "ip", "forwarding"],
        &[Param::Choice(&["status", "failures", "differences"])],
        "Forwarding applications",
        Handler::Report,
    ),
];
fn summary(r: &Report) -> String {
    format!(
        "Forwarding sync={:?} route={:?} rib={:?} owned={} last_loss={:?} {:?}\nReady indicates observation only",
        r.state, r.route, r.version, r.remaining, r.last_loss, r.stats
    )
}
pub fn status(q: &Query, ns: &mut u64) -> String {
    summary(&timed(ns, || q.report()))
}
fn results(r: &Report, mode: &str) -> String {
    let mut out = vec![summary(r)];
    for (p, a) in r.applications.iter() {
        if match mode {
            "status" => true,
            "differences" => *a != Application::Installed,
            _ => matches!(a, Application::Conflict | Application::Failed(_)),
        } {
            out.push(format!("{} {a:?}", path::key(*p)))
        }
    }
    for (p, error) in r.withdrawals.iter() {
        out.push(format!("{} withdrawal failed: {error}", path::key(*p)))
    }
    out.join("\n")
}

impl Handler {
    pub fn execute(self, q: &Query, args: &[Value<'_>], ns: &mut u64) -> Output {
        let report = timed(ns, || q.report());
        match (self, args) {
            (Self::Report, [Value::Choice(mode)]) => Ok(results(&report, mode)),
            (Self::Fib, [Value::Prefix(ip, len)]) => {
                let prefix = Prefix::new(*ip, *len)?;
                let row = timed(ns, || q.get(prefix)).map_err(|_| "FIB unavailable")?;
                Ok(format!(
                    "{}\n{}",
                    header(&report),
                    row.as_ref().map(line).unwrap_or_else(|| "not found".into())
                ))
            }
            _ => Err("invalid forwarding arguments".into()),
        }
    }
}
fn header(report: &Report) -> String {
    format!(
        "FIB confirmed NOS IPv4 single paths only (Linux main subset) sync={:?} rib={:?}",
        report.state, report.version
    )
}
fn line(row: &Confirmed) -> String {
    format!(
        "{} table={} protocol={} metric={}",
        path::path(&row.path),
        row.table,
        row.protocol,
        row.metric
    )
}
pub fn page(
    q: &Query,
    after: Option<Prefix>,
    size: usize,
    ns: &mut u64,
) -> Result<(String, Option<Prefix>), String> {
    let mut lines = Vec::with_capacity(size.min(1024) + 1);
    {
        let report = timed(ns, || q.report());
        if after.is_none() {
            lines.push(header(&report));
        } else if matches!(
            report.state,
            crate::State::Lost(_)
                | crate::State::Stopped
                | crate::State::Aborted
                | crate::State::Waiting
        ) {
            return Err("FIB unavailable".into());
        }
    }
    let (rows, next) = timed(ns, || q.reader().page(after, size))?;
    lines.extend(rows.iter().map(line));
    Ok((lines.join("\n"), next))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::State;
    #[test]
    fn continuation_checks_current_forwarding_status() {
        let (_writer, table) = crate::create_fib();
        let (tx, rx) = tokio::sync::watch::channel(Report::default());
        let query = Query { table, rx };
        let last = Some(Prefix::new(0.into(), 0).unwrap());
        tx.send_modify(|v| v.state = State::Lost("socket".into()));
        assert_eq!(
            page(&query, last, 1, &mut 0).unwrap_err(),
            "FIB unavailable"
        );
        tx.send_modify(|v| v.state = State::Ready);
        assert_eq!(
            page(&query, last, 1, &mut 0).unwrap(),
            (String::new(), None)
        );
    }
    #[test]
    fn separate_application_and_withdrawal_errors() {
        let mut report = Report {
            state: State::Lost("socket".into()),
            ..Default::default()
        };
        for (i, app) in [
            Application::Installed,
            Application::Pending,
            Application::Conflict,
            Application::Failed("rejected".into()),
        ]
        .into_iter()
        .enumerate()
        {
            let p = nos_model_route::Prefix::new((i as u32).into(), 32).unwrap();
            std::sync::Arc::make_mut(&mut report.applications).insert(p, app);
            std::sync::Arc::make_mut(&mut report.withdrawals).insert(p, "denied".into());
        }
        let all = results(&report, "status");
        assert!(all.contains("Installed") && all.contains("Lost"));
        let diff = results(&report, "differences");
        assert!(!diff.contains("Installed") && diff.contains("Pending"));
        let errors = results(&report, "failures");
        assert!(
            !errors.contains("Pending")
                && errors.contains("Conflict")
                && errors.contains("rejected")
                && errors.contains("withdrawal failed: denied")
        );
    }
}
