use crate::Query;
use nos_cli_spec::{Command, Mode::*, Output, Param, Value, timed};
use nos_model_interface::{Address, Admin, InterfaceConfigTable};
use nos_platform::config::tables::{Candidate, ConfigError::Invalid, ConfigTable};
#[derive(Clone, Copy)]
pub enum Handler {
    Select,
    Remove,
    Down,
    Up,
    Mtu,
    Add,
    Delete,
    Show,
    Status,
}
const NAME: Param = Param::Interface(|s| InterfaceConfigTable::check(s, None));
pub const COMMANDS: &[Command<Handler>] = &[
    Command::new(
        Config,
        &["interface"],
        &[NAME],
        "Select interface",
        Handler::Select,
    ),
    Command::new(
        Config,
        &["no", "interface"],
        &[NAME],
        "Remove configuration",
        Handler::Remove,
    ),
    Command::new(
        Interface,
        &["shutdown"],
        &[],
        "Disable interface",
        Handler::Down,
    ),
    Command::new(
        Interface,
        &["no", "shutdown"],
        &[],
        "Enable interface",
        Handler::Up,
    ),
    Command::new(
        Interface,
        &["mtu"],
        &[Param::Integer("MTU", 68, 65535)],
        "IPv4 MTU in bytes",
        Handler::Mtu,
    ),
    Command::new(
        Interface,
        &["ip", "address"],
        &[Param::Cidr],
        "Add IPv4 address",
        Handler::Add,
    ),
    Command::new(
        Interface,
        &["no", "ip", "address"],
        &[Param::Cidr],
        "Remove IPv4 address",
        Handler::Delete,
    ),
    Command::new(
        Any,
        &["show", "interface"],
        &[NAME],
        "Display interfaces",
        Handler::Show,
    )
    .optional(),
    Command::new(
        Any,
        &["show", "interface", "status"],
        &[],
        "Application status",
        Handler::Status,
    ),
    Command::new(
        Any,
        &["show", "ip", "interface", "brief"],
        &[],
        "Display interfaces",
        Handler::Show,
    ),
];

impl Handler {
    pub fn execute(
        self,
        q: &Query,
        table: &ConfigTable<InterfaceConfigTable>,
        candidate: Option<&mut Candidate>,
        selected: &mut Option<String>,
        args: &[Value<'_>],
        ns: &mut u64,
    ) -> Output {
        use Handler::*;
        match (self, args) {
            (Status, []) => return show(q, None, true, ns),
            (Show, []) => return show(q, None, false, ns),
            (Show, [Value::Interface(name)]) => return show(q, Some(name), false, ns),
            _ => {}
        }
        let tx = candidate.ok_or("configure terminal first")?;
        let error = |e| format!("{e:?}");
        if let (Remove, [Value::Interface(name)]) = (self, args) {
            tx.edit(table, name.to_string(), None).map_err(error)?;
            *selected = None;
            return Ok("candidate updated".into());
        }
        if let (Select, [Value::Interface(name)]) = (self, args) {
            tx.update(table, name.to_string(), |v| Ok(Some(v.unwrap_or_default())))
                .map_err(error)?;
            *selected = Some(name.to_string());
            return Ok(format!("interface {name}"));
        }
        let name = selected.as_ref().ok_or("select interface first")?;
        tx.update(table, name.clone(), |old| {
            let mut s = old.ok_or(Invalid("unknown interface"))?;
            match (self, args) {
                (Down, []) => s.admin = Some(Admin::Down),
                (Up, []) => s.admin = Some(Admin::Up),
                (Mtu, [Value::Integer(v)]) => s.mtu = Some(*v as u32),
                (Add | Delete, [Value::Cidr(ip, length)]) => {
                    let addr = Address {
                        ip: *ip,
                        length: *length,
                    };
                    if matches!(self, Delete) {
                        let pos = s
                            .addresses
                            .iter()
                            .position(|x| *x == addr)
                            .ok_or(Invalid("address absent"))?;
                        s.addresses.remove(pos);
                    } else if s.addresses.len() < 32 {
                        s.addresses.push(addr)
                    } else {
                        return Err(Invalid("address limit"));
                    }
                }
                _ => return Err(Invalid("invalid interface command")),
            }
            Ok(Some(s))
        })
        .map_err(error)?;
        Ok("candidate updated".into())
    }
}
pub fn show(q: &Query, name: Option<&str>, status: bool, ns: &mut u64) -> Output {
    let r = timed(ns, || q.report());
    let mut out = vec![format!(
        "Interface sync={:?} config={:?} writes={} recoveries={}",
        r.sync, r.version, r.writes, r.recoveries
    )];
    if status {
        for (n, a) in r.applications {
            out.push(format!("{n} {a:?}"))
        }
        return Ok(out.join("\n"));
    }
    let rows = match name {
        None => timed(ns, || q.all()),
        Some(name) => timed(ns, || q.get(name)).map(|row| row.into_iter().collect()),
    }
    .map_err(|_| "interface table unavailable")?;
    if rows.is_empty()
        && let Some(name) = name
    {
        if let Some(app) = r.applications.get(name) {
            out.push(format!("{name} absent {app:?}"))
        } else {
            return Err("interface not found".into());
        }
    }
    for row in rows {
        let mac = row
            .mac
            .map(|v| {
                v.iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(":")
            })
            .unwrap_or_else(|| "-".into());
        let ips = row
            .addresses
            .iter()
            .map(|a| format!("{}/{}", a.ip, a.length))
            .collect::<Vec<_>>()
            .join(",");
        let app = r
            .applications
            .get(&row.name)
            .map(|a| format!("{a:?}"))
            .unwrap_or_else(|| "unmanaged".into());
        out.push(format!(
            "{} ifindex={} admin={:?} oper={:?} mtu={} mac={mac} ipv4={ips} {app}",
            row.name, row.index, row.admin, row.oper, row.mtu
        ))
    }
    Ok(out.join("\n"))
}
