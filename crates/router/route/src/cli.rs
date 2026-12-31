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
            (Show, []) => show(q, None, false, ns),
            (Candidates, []) => show(q, None, true, ns),
            (Show, [Value::Prefix(ip, len)]) => show(q, Some(Prefix::new(*ip, *len)?), false, ns),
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
fn show(q: &Query, prefix: Option<Prefix>, candidates: bool, ns: &mut u64) -> Output {
    let mut out = vec![status(q, ns)?];
    if candidates {
        let statics = timed(ns, || q.statics());
        for (s, d) in statics.iter() {
            out.push(format!("{} via {} {d:?}", key(s.destination), s.gateway))
        }
        return Ok(out.join("\n"));
    }

    let rows = match prefix {
        None => timed(ns, || q.all()),
        Some(p) => timed(ns, || q.get(p)).map(|row| row.into_iter().collect()),
    }
    .map_err(|_| "RIB unavailable")?;
    if rows.is_empty() && prefix.is_some() {
        out.push("not found".into())
    }
    out.extend(rows.iter().map(path));
    Ok(out.join("\n"))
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
