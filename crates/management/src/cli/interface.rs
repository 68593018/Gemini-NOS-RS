use super::*;
use nos_model::interface::{Address, Admin};
use nos_network::interface::Query;

impl Session {
    pub(super) fn edit_interface(&mut self, args: &[&str]) -> Output {
        let map = &mut self
            .candidate
            .as_mut()
            .ok_or("configure terminal first")?
            .edit()
            .interfaces
            .0;
        if let ["interface", name] = args {
            if name.len() > 15 || map.len() >= 1024 && !map.contains_key(*name) {
                return Err("interface limit".into());
            }
            map.entry(name.to_string()).or_default();
            self.interface = Some(name.to_string());
            return Ok(format!("interface {name}"));
        }
        let name = self.interface.as_ref().ok_or("select interface first")?;
        let s = map.get_mut(name).ok_or("unknown interface")?;
        match args {
            ["shutdown"] => s.admin = Some(Admin::Down),
            ["no", "shutdown"] => s.admin = Some(Admin::Up),
            ["mtu", v] => s.mtu = Some(v.parse().map_err(|_| "invalid MTU")?),
            ["ip", "address", a] | ["no", "ip", "address", a] => {
                let (ip, length) = cidr(a)?;
                let addr = Address { ip, length };
                if args[0] == "no" {
                    let pos = s
                        .addresses
                        .iter()
                        .position(|x| *x == addr)
                        .ok_or("address absent")?;
                    s.addresses.remove(pos);
                } else if s.addresses.len() < 32 {
                    s.addresses.push(addr)
                } else {
                    return Err("address limit".into());
                }
            }
            _ => return Err("invalid interface command".into()),
        }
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
