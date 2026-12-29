use std::path::PathBuf;

pub const VERSION: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));
const HELP: &str = "nos-router [--socket PATH] [--startup PATH] [--enable-forwarding]
  --socket PATH   Management UDS (default /run/gemini-nos/router.sock)
  --startup PATH  Config Center file (default /var/lib/gemini-nos/startup.bin)
  --enable-forwarding  Enable IPv4 forwarding in this network namespace if off
  --help          Print this help
  --version       Print product version
Use private owner directories (0700). Requires CAP_NET_ADMIN and IPv4 forwarding.";
pub struct Args {
    pub socket: PathBuf,
    pub startup: PathBuf,
    pub enable: bool,
}
impl Args {
    pub fn parse(mut words: impl Iterator<Item = String>) -> Result<Option<Self>, String> {
        let (mut socket, mut startup, mut enable) = (None, None, false);
        while let Some(flag) = words.next() {
            match flag.as_str() {
                "--version" | "--help"
                    if socket.is_none()
                        && startup.is_none()
                        && !enable
                        && words.next().is_none() =>
                {
                    println!("{}", if flag == "--help" { HELP } else { VERSION });
                    return Ok(None);
                }
                "--enable-forwarding" if !enable => enable = true,
                "--socket" | "--startup" => {
                    let target = if flag == "--socket" {
                        &mut socket
                    } else {
                        &mut startup
                    };
                    if target.is_some() {
                        return Err(format!("duplicate {flag}"));
                    }
                    let path = words
                        .next()
                        .filter(|v| !v.is_empty() && !v.starts_with("--"))
                        .ok_or_else(|| format!("{flag} requires PATH"))?;
                    *target = Some(PathBuf::from(path));
                }
                _ => return Err(format!("invalid arguments at {flag:?}, see --help")),
            }
        }
        Ok(Some(Self {
            socket: socket.unwrap_or_else(|| "/run/gemini-nos/router.sock".into()),
            startup: startup.unwrap_or_else(|| "/var/lib/gemini-nos/startup.bin".into()),
            enable,
        }))
    }
}
