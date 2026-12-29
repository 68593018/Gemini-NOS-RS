use super::*;
use nos_network::forwarding::{Application, Query, Report};
fn summary(r: &Report) -> String {
    format!(
        "Forwarding sync={:?} route={:?} rib={:?} owned={} last_loss={:?} {:?}\nReady indicates observation only",
        r.state, r.route, r.version, r.remaining, r.last_loss, r.stats
    )
}
pub(super) fn status(q: &Query, ns: &mut u64) -> String {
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
pub(super) fn show(q: &Query, domain: &str, args: &[&str], ns: &mut u64) -> Output {
    let report = timed(ns, || q.report());
    if domain == "forwarding" {
        return match args {
            [mode @ ("status" | "failures" | "differences")] => Ok(results(&report, mode)),
            _ => Err("expected status, failures or differences".into()),
        };
    }
    let mut out = vec![format!(
        "FIB confirmed NOS IPv4 single paths only (Linux main subset) sync={:?} rib={:?}",
        report.state, report.version
    )];
    let rows = match args {
        [] => timed(ns, || q.all()),
        [p] => {
            let p = path::prefix(p)?;
            timed(ns, || q.get(p)).map(|row| row.into_iter().collect())
        }
        _ => return Err("expected optional prefix".into()),
    }
    .map_err(|_| "FIB unavailable")?;
    if rows.is_empty() && !args.is_empty() {
        out.push("not found".into())
    }
    for row in rows {
        out.push(format!(
            "{} table={} protocol={} metric={}",
            path::path(&row.path),
            row.table,
            row.protocol,
            row.metric
        ))
    }
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nos_network::forwarding::State;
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
            let p = nos_model::route::Prefix::new((i as u32).into(), 32).unwrap();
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
