mod config;
#[cfg(feature = "forwarding")]
mod forwarding;
#[cfg(feature = "interface")]
mod interface;
#[cfg(any(feature = "route", feature = "forwarding"))]
mod path;
#[cfg(feature = "route")]
mod route;
use crate::{server::Management, session::Session};
type Output = Result<String, String>;

fn help() -> String {
    [
        "help | ? | exit | show version | show system status",
        "configure terminal | commit | abort | rollback [VERSION] | rollback to VERSION | show configuration history | save",
        "show candidate-config | show running-config | show startup-config | show configuration diff",
        #[cfg(feature = "interface")]
        "interface NAME | [no] ip address IPv4/LEN | mtu N | [no] shutdown\nshow interface [NAME|status] | show ip interface brief",
        #[cfg(feature = "route")]
        "[no] ip route PREFIX GATEWAY | show ip route [PREFIX|candidates|status]",
        #[cfg(feature = "forwarding")]
        "show ip fib [PREFIX] | show ip forwarding status|failures|differences",
    ].join("\n")
}
#[cfg(any(feature = "interface", feature = "route", feature = "forwarding"))]
fn timed<T>(ns: &mut u64, f: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let value = f();
    *ns += start.elapsed().as_nanos() as u64;
    value
}
#[cfg(any(feature = "interface", feature = "route", feature = "forwarding"))]
fn cidr(text: &str) -> Result<(std::net::Ipv4Addr, u8), String> {
    let (ip, len) = text.split_once('/').ok_or("expected IPv4/LEN")?;
    Ok((
        ip.parse().map_err(|_| "invalid IPv4 address")?,
        len.parse().map_err(|_| "invalid prefix length")?,
    ))
}
impl Session {
    pub async fn execute(&mut self, m: &Management, line: &str, ns: &mut u64) -> Output {
        if line.chars().any(|c| c.is_control() && c != '\t') {
            return Err("control character".into());
        }
        let words: Vec<_> = line.split_whitespace().collect();
        let args = words.as_slice();
        match args {
            ["help"] | ["?"] => Ok(help()),
            ["exit"] => {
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
            ["show", "version"] => Ok(m.identity.clone()),
            ["show", "system", "status"] => {
                let mut lines = vec![
                    format!("Running version={}", m.config.version()?),
                    m.identity.clone(),
                ];
                #[cfg(feature = "interface")]
                lines.push(interface::show(&m.queries.interface, &["status"], ns)?);
                #[cfg(feature = "route")]
                lines.push(route::show(&m.queries.route, &["status"], ns)?);
                #[cfg(feature = "forwarding")]
                lines.push(forwarding::status(&m.queries.forwarding, ns));
                let _ = (&mut lines, ns, &m.queries);
                Ok(lines.join("\n"))
            }
            ["save"] | ["show", "startup-config"] => config::disk(m, args == ["save"]).await,
            #[cfg(feature = "interface")]
            ["show", "interface", rest @ ..] => interface::show(&m.queries.interface, rest, ns),
            #[cfg(feature = "interface")]
            ["show", "ip", "interface", "brief"] => interface::show(&m.queries.interface, &[], ns),
            #[cfg(feature = "route")]
            ["show", "ip", "route", rest @ ..] => route::show(&m.queries.route, rest, ns),
            #[cfg(feature = "forwarding")]
            ["show", "ip", domain @ ("fib" | "forwarding"), rest @ ..] => {
                forwarding::show(&m.queries.forwarding, domain, rest, ns)
            }
            #[cfg(feature = "interface")]
            ["interface", _]
            | ["no", "interface", _]
            | ["ip", "address", _]
            | ["no", "ip", "address", _]
            | ["mtu", _]
            | ["shutdown"]
            | ["no", "shutdown"] => self.edit_interface(m, args),
            #[cfg(feature = "route")]
            ["ip", "route", _, _] | ["no", "ip", "route", _, _] => self.edit_route(m, args),
            _ => self.config(m, args),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn selected_commands_only() {
        let text = super::help();
        assert_eq!(text.contains("show interface"), cfg!(feature = "interface"));
        assert_eq!(text.contains("show ip route"), cfg!(feature = "route"));
        assert_eq!(text.contains("show ip fib"), cfg!(feature = "forwarding"));
    }
}
