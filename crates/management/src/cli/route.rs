use super::path::{key, path, prefix};
use super::*;
use nos_model::route::StaticRoute;
use nos_network::route::Query;
impl Session {
    pub(super) fn edit_route(&mut self, args: &[&str]) -> Output {
        let routes = &mut self
            .candidate
            .as_mut()
            .ok_or("configure terminal first")?
            .edit()
            .routes
            .0;
        let r = StaticRoute {
            destination: prefix(args[args.len() - 2])?,
            gateway: args[args.len() - 1]
                .parse()
                .map_err(|_| "invalid gateway")?,
        };
        if args[0] == "no" {
            let i = routes.iter().position(|s| *s == r).ok_or("route absent")?;
            routes.remove(i);
        } else if routes.len() < 16384 {
            routes.push(r)
        } else {
            return Err("route limit".into());
        }
        Ok("candidate updated".into())
    }
}
pub(super) fn show(q: &Query, args: &[&str], ns: &mut u64) -> Output {
    let r = timed(ns, || q.report());
    let mut out = vec![format!(
        "RIB sync={:?} version={} config={:?} interface={:?}",
        r.sync, r.rib_version, r.config_version, r.interface_version
    )];
    let rows = match args {
        ["status"] => return Ok(out.remove(0)),
        ["candidates"] => {
            let statics = timed(ns, || q.statics());
            for (s, d) in statics.iter() {
                out.push(format!("{} via {} {d:?}", key(s.destination), s.gateway))
            }
            return Ok(out.join("\n"));
        }
        [] => timed(ns, || q.all()),
        [p] => {
            let p = prefix(p)?;
            timed(ns, || q.get(p)).map(|row| row.into_iter().collect())
        }
        _ => return Err("expected prefix, candidates or status".into()),
    }
    .map_err(|_| "RIB unavailable")?;
    if rows.is_empty() && !args.is_empty() {
        out.push("not found".into())
    }
    out.extend(rows.iter().map(path));
    Ok(out.join("\n"))
}
