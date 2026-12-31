use crate::Query;
use nos_cli_spec::{Command, Mode::*, Output, Param, Value, timed};
use nos_model_route::{Entry, Prefix, StaticRoute, StaticRouteConfigTable};
use nos_platform::config::tables::{Candidate, ConfigTable};
#[derive(Clone, Copy)]
pub enum Handler {
    Add,
    Delete,
    Show,
    Candidates,
    Status,
}
pub const COMMANDS: &[Command<Handler>] = &[
    Command::new(
        Config,
        &["ip", "route"],
        &[Param::Prefix, Param::Address],
        "Add static route via IPv4 gateway",
        Handler::Add,
    ),
    Command::new(
        Config,
        &["no", "ip", "route"],
        &[Param::Prefix, Param::Address],
        "Remove static route",
        Handler::Delete,
    ),
    Command::new(
        Any,
        &["show", "ip", "route"],
        &[Param::Prefix],
        "Selected IPv4 routes",
        Handler::Show,
    )
    .optional(),
    Command::new(
        Any,
        &["show", "ip", "route", "status"],
        &[],
        "RIB status",
        Handler::Status,
    ),
    Command::new(
        Any,
        &["show", "ip", "route", "candidates"],
        &[],
        "Static route decisions",
        Handler::Candidates,
    ),
];

impl Handler {
    pub fn execute(
        self,
        q: &Query,
        table: &ConfigTable<StaticRouteConfigTable>,
        candidate: Option<&mut Candidate>,
        args: &[Value<'_>],
        ns: &mut u64,
    ) -> Output {
        use Handler::*;
        match (self, args) {
            (Status, []) => status(q, ns),

            (Candidates, []) => candidates(q, ns),
            (Show, [Value::Prefix(ip, len)]) => point(q, Prefix::new(*ip, *len)?, ns),
            (Add | Delete, [Value::Prefix(ip, len), Value::Address(gateway)]) => {
                let tx = candidate.ok_or("configure terminal first")?;
                let r = StaticRoute {
                    destination: Prefix::new(*ip, *len)?,
                    gateway: *gateway,
                };
                tx.update(table, r, |value| match (matches!(self, Delete), value) {
                    (true, None) => Err(nos_platform::config::tables::ConfigError::Invalid(
                        "route absent",
                    )),
                    (false, Some(_)) => Err(nos_platform::config::tables::ConfigError::Invalid(
                        "duplicate static route",
                    )),
                    (delete, _) => Ok((!delete).then_some(())),
                })
                .map_err(|e| format!("{e:?}"))?;
                Ok("candidate updated".into())
            }
            _ => Err("invalid route arguments".into()),
        }
    }
}
pub fn status(q: &Query, ns: &mut u64) -> Output {
    let r = timed(ns, || q.report());
    Ok(format!(
        "RIB sync={:?} version={} config={:?} interface={:?}",
        r.sync, r.rib_version, r.config_version, r.interface_version
    ))
}
fn candidates(q: &Query, ns: &mut u64) -> Output {
    let mut out = vec![status(q, ns)?];
    let statics = timed(ns, || q.statics());
    for (s, d) in statics.iter() {
        out.push(format!("{} via {} {d:?}", key(s.destination), s.gateway))
    }
    Ok(out.join("\n"))
}
fn point(q: &Query, p: Prefix, ns: &mut u64) -> Output {
    let header = status(q, ns)?;
    let row = timed(ns, || q.get(p)).map_err(|_| "RIB unavailable")?;
    Ok(format!(
        "{header}\n{}",
        row.as_ref().map(path).unwrap_or_else(|| "not found".into())
    ))
}
pub fn page(
    q: &Query,
    after: Option<Prefix>,
    size: usize,
    ns: &mut u64,
) -> Result<(String, Option<Prefix>), String> {
    let mut lines = Vec::with_capacity(size.min(1024) + 1);
    if after.is_none() {
        lines.push(status(q, ns)?);
    } else if matches!(
        q.report().sync,
        crate::Sync::Stopped | crate::Sync::Waiting(_)
    ) {
        return Err("RIB unavailable".into());
    }
    let (rows, next) = timed(ns, || q.reader().page(after, size))?;
    lines.extend(rows.iter().map(path));
    Ok((lines.join("\n"), next))
}
pub fn key(p: Prefix) -> String {
    format!("{}/{}", p.network(), p.length())
}
pub fn path(e: &Entry) -> String {
    let h = &e.next_hop;
    format!(
        "{} {:?} via {} dev {} ifindex={}",
        key(e.destination),
        e.source,
        h.gateway
            .map(|g| g.to_string())
            .unwrap_or_else(|| "-".into()),
        h.interface,
        h.index
    )
}

#[cfg(test)]
#[test]
fn continuation_checks_current_route_status() {
    let (_writer, reader) = crate::create_rib();
    let (tx, view) = tokio::sync::watch::channel(crate::View::default());
    let query = Query { reader, view };
    let last = Some(Prefix::new(0.into(), 0).unwrap());
    tx.send_modify(|v| v.report.sync = crate::Sync::Stopped);
    assert_eq!(
        page(&query, last, 1, &mut 0).unwrap_err(),
        "RIB unavailable"
    );
    tx.send_modify(|v| v.report.sync = crate::Sync::Ready);
    assert_eq!(
        page(&query, last, 1, &mut 0).unwrap(),
        (String::new(), None)
    );
}
