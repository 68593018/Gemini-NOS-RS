use std::path::PathBuf;

pub const VERSION: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));
const HELP: &str = "nos-router [--socket PATH] [--startup PATH] [--enable-forwarding] [--runtime current|multi] [--workers auto|1|2|4]
  --runtime       current (default) or multi
  --workers       multi only, default auto (available parallelism)
  --socket PATH   Management UDS (default /run/gemini-nos/router.sock)
  --startup PATH  Config Center file (default /var/lib/gemini-nos/startup.bin)
  --enable-forwarding  Enable IPv4 forwarding in this network namespace if off
  --help          Print this help
  --version       Print product version
Use private owner directories (0700). Requires CAP_NET_ADMIN and IPv4 forwarding.";
pub struct Args {
    pub workers: Option<usize>,
    pub socket: PathBuf,
    pub startup: PathBuf,
    pub enable: bool,
}
impl Args {
    pub fn parse(mut words: impl Iterator<Item = String>) -> Result<Option<Self>, String> {
        let (mut socket, mut startup, mut enable) = (None, None, false);
        let (mut mode, mut workers) = (None, None);
        while let Some(flag) = words.next() {
            match flag.as_str() {
                "--version" | "--help"
                    if mode.is_none()
                        && workers.is_none()
                        && socket.is_none()
                        && startup.is_none()
                        && !enable
                        && words.next().is_none() =>
                {
                    println!("{}", if flag == "--help" { HELP } else { VERSION });
                    return Ok(None);
                }
                "--runtime" if mode.is_none() => {
                    mode = Some(match words.next().as_deref() {
                        Some("current") => false,
                        Some("multi") => true,
                        _ => return Err("--runtime requires current or multi".into()),
                    })
                }
                "--workers" if workers.is_none() => {
                    workers = Some(match words.next().as_deref() {
                        Some("auto") => None,
                        Some("1") => Some(1),
                        Some("2") => Some(2),
                        Some("4") => Some(4),
                        _ => return Err("--workers requires auto, 1, 2 or 4".into()),
                    })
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
        let workers = if mode.unwrap_or(false) {
            Some(match workers.flatten() {
                Some(n) => n,
                None => std::thread::available_parallelism()
                    .map_err(|e| e.to_string())?
                    .get(),
            })
        } else if workers.is_some() {
            return Err("--workers requires --runtime multi".into());
        } else {
            None
        };
        Ok(Some(Self {
            workers,
            socket: socket.unwrap_or_else(|| "/run/gemini-nos/router.sock".into()),
            startup: startup.unwrap_or_else(|| "/var/lib/gemini-nos/startup.bin".into()),
            enable,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workers(flags: &str) -> Result<Option<usize>, String> {
        Ok(Args::parse(flags.split_whitespace().map(String::from))?
            .unwrap()
            .workers)
    }

    #[test]
    fn runtime_modes() {
        assert_eq!(workers(""), Ok(None));
        assert_eq!(workers("--runtime current"), Ok(None));
        for n in [1, 2, 4] {
            assert_eq!(
                workers(&format!("--workers {n} --runtime multi")),
                Ok(Some(n))
            );
        }
        let auto = Some(std::thread::available_parallelism().unwrap().get());
        assert_eq!(workers("--runtime multi"), Ok(auto));
        assert_eq!(workers("--runtime multi --workers auto"), Ok(auto));
        for bad in [
            "--workers auto",
            "--runtime current --workers 1",
            "--runtime multi --workers 0",
            "--runtime multi --workers 3",
            "--runtime multi --runtime current",
            "--runtime multi --workers 1 --workers 2",
            "--runtime multi --workers",
            "--runtime",
            "--runtime bogus",
            "--runtime current --help",
        ] {
            assert!(workers(bad).is_err(), "{bad}");
        }
    }
}
