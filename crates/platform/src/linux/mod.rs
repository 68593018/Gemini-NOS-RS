//! Linux namespace-local access. Enter the namespace before opening sockets.
//! Use a Tokio runtime with I/O and time enabled. Drop to close.
mod connection;
mod event;
mod interface;
mod route;

pub use connection::Linux;
pub use event::{Event, Events};
pub use interface::{Address, Link};
pub use route::Route;
use std::{fmt, io, net::Ipv4Addr};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Permission(i32),
    NotFound(Option<i32>),
    Invalid(&'static str),
    Exists(i32),
    Kernel(io::ErrorKind, i32),
    Connection(String),
    Parse(String),
    Resync(String),
    Io(String),
}
pub type Result<T> = std::result::Result<T, Error>;
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

impl Error {
    fn errno(n: i32) -> Self {
        match n {
            1 | 13 => Self::Permission(n),
            2 | 3 | 19 | 99 => Self::NotFound(Some(n)),
            17 => Self::Exists(n),
            105 => Self::Resync("ENOBUFS (105)".into()),
            _ => Self::Kernel(io::Error::from_raw_os_error(n).kind(), n),
        }
    }
    fn socket(e: io::Error) -> Self {
        match e.raw_os_error() {
            Some(n @ (1 | 13 | 105)) => Self::errno(n),
            _ => Self::Connection(e.to_string()),
        }
    }
    fn file(e: io::Error) -> Self {
        match e.raw_os_error() {
            Some(n @ (1 | 13)) => Self::Permission(n),
            _ => Self::Io(e.to_string()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefix {
    pub ip: Ipv4Addr,
    length: u8,
}
impl Prefix {
    pub fn new(ip: Ipv4Addr, length: u8) -> Result<Self> {
        if length > 32 {
            return Err(Error::Invalid("IPv4 prefix > 32"));
        }
        Ok(Self { ip, length })
    }
    pub fn length(self) -> u8 {
        self.length
    }
    fn network(self) -> Ipv4Addr {
        Ipv4Addr::from(
            u32::from(self.ip)
                & u32::MAX
                    .checked_shl(32 - u32::from(self.length))
                    .unwrap_or_default(),
        )
    }
}
const FORWARD: &str = "/proc/sys/net/ipv4/ip_forward";
/// Applies to the calling thread's current network namespace.
pub fn forwarding() -> Result<bool> {
    match std::fs::read_to_string(FORWARD)
        .map_err(Error::file)?
        .trim()
    {
        "0" => Ok(false),
        "1" => Ok(true),
        x => Err(Error::Parse(x.into())),
    }
}
/// Linux may reset IPv4 host/router defaults when this value changes.
pub fn set_forwarding(enabled: bool) -> Result<()> {
    std::fs::write(FORWARD, if enabled { "1\n" } else { "0\n" }).map_err(Error::file)
}

#[cfg(test)]
mod tests;
