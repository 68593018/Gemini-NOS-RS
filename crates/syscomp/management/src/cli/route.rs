use super::path::{key, path, prefix};
use super::*;
use nos_model_route::StaticRoute;
use nos_route::Query;
impl Session {
    pub(super) fn edit_route(&mut self, m: &Management, args: &[&str]) -> Output {
        let tx = self.candidate.as_mut().ok_or("configure terminal first")?;
        let r = StaticRoute {
            destination: prefix(args[args.len() - 2])?,
            gateway: args[args.len() - 1]
                .parse()
                .map_err(|_| "invalid gateway")?,
        };
        tx.update(&m.config.routes, r, |value| {
            match (args[0] == "no", value) {
                (true, None) => Err(nos_platform::config::tables::ConfigError::Invalid(
                    "route absent",
                )),
                (false, Some(_)) => Err(nos_platform::config::tables::ConfigError::Invalid(
                    "duplicate static route",
                )),
                (delete, _) => Ok((!delete).then_some(())),
            }
        })
        .map_err(crate::running::error)?;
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
