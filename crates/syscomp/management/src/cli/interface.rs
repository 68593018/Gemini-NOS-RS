use super::*;
use nos_interface::Query;
use nos_model_interface::{Address, Admin};

impl Session {
    pub(super) fn edit_interface(&mut self, m: &Management, args: &[&str]) -> Output {
        use crate::running::error;
        use nos_platform::config::tables::ConfigError::Invalid;
        let tx = self.candidate.as_mut().ok_or("configure terminal first")?;
        let table = &m.config.interfaces;
        if let ["no", "interface", name] = args {
            tx.edit(table, name.to_string(), None).map_err(error)?;
            self.interface = None;
            return Ok("candidate updated".into());
        }
        if let ["interface", name] = args {
            tx.update(table, name.to_string(), |v| Ok(Some(v.unwrap_or_default())))
                .map_err(error)?;
            self.interface = Some(name.to_string());
            return Ok(format!("interface {name}"));
        }
        let name = self.interface.as_ref().ok_or("select interface first")?;
        tx.update(table, name.clone(), |old| {
            let mut s = old.ok_or(Invalid("unknown interface"))?;
            match args {
                ["shutdown"] => s.admin = Some(Admin::Down),
                ["no", "shutdown"] => s.admin = Some(Admin::Up),
                ["mtu", v] => s.mtu = Some(v.parse().map_err(|_| Invalid("invalid MTU"))?),
                ["ip", "address", a] | ["no", "ip", "address", a] => {
                    let (ip, length) = cidr(a).map_err(|_| Invalid("invalid CIDR"))?;
                    let addr = Address { ip, length };
                    if args[0] == "no" {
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
pub(super) fn show(q: &Query, args: &[&str], ns: &mut u64) -> Output {
    let r = timed(ns, || q.report());
    let mut out = vec![format!(
        "Interface sync={:?} config={:?} writes={} recoveries={}",
        r.sync, r.version, r.writes, r.recoveries
    )];
    if args == ["status"] {
        for (n, a) in r.applications {
            out.push(format!("{n} {a:?}"))
        }
        return Ok(out.join("\n"));
    }
    let rows = match args {
        [] => timed(ns, || q.all()),
        [name] => timed(ns, || q.get(name)).map(|row| row.into_iter().collect()),
        _ => return Err("expected interface name".into()),
    }
    .map_err(|_| "interface table unavailable")?;
    if rows.is_empty()
        && let [name] = args
    {
        if let Some(app) = r.applications.get(*name) {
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
