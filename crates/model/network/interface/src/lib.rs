//! Names identify configuration targets. Kernel indices are observations only.
use nos_contract::{TableSpec, Validate};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::Ipv4Addr,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub ip: Ipv4Addr,
    pub length: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Admin {
    Up,
    Down,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub admin: Option<Admin>,
    pub mtu: Option<u32>,
    pub addresses: Vec<Address>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interfaces(pub BTreeMap<String, Settings>);

pub struct InterfaceConfigTable;
impl TableSpec for InterfaceConfigTable {
    type Key=String;
    type Entry=Settings;
    const NAME:&'static str="interface.config";
}
impl InterfaceConfigTable {
    pub fn check(name:&str,value:Option<&Settings>)->Result<(),&'static str>{
            if name.is_empty()
                || name.len() > 15
                || matches!(name, "." | "..")
                || name
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '/' | ':'))
            {
                return Err("invalid interface name");
            }
let Some(s)=value else{return Ok(())};
 if s.mtu.is_some_and(|m| !(68..=65535).contains(&m)) {
                return Err("invalid IPv4 MTU");
            }
            let mut seen = BTreeSet::new();
            for a in &s.addresses {
                if a.length > 32
                    || a.ip.octets()[0] == 0
                    || a.ip.octets()[0] >= 224
                    || !seen.insert(a.ip)
                {
                    return Err("invalid or duplicate IPv4 address");
                }
            }
Ok(())
    }
}
impl Validate for Interfaces {
    type Error = String;
    fn validate(&self) -> Result<(), String> {
        for (name, s) in &self.0 {
            InterfaceConfigTable::check(name,Some(s)).map_err(|e|format!("{name}: {e}"))?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Oper {
    Unknown,
    NotPresent,
    Down,
    LowerLayerDown,
    Testing,
    Dormant,
    Up,
    Other(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub name: String,
    pub index: u32,
    pub admin: Admin,
    pub oper: Oper,
    pub mtu: u32,
    pub mac: Option<Vec<u8>>,
    pub addresses: BTreeSet<Address>,
}

pub struct InterfaceTable;
impl TableSpec for InterfaceTable {
    type Key = String;
    type Entry = State;
    const NAME: &'static str = "Interface";
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, mtu: Option<u32>, addresses: Vec<Address>) -> bool {
        Interfaces(
            [(
                name.into(),
                Settings {
                    admin: None,
                    mtu,
                    addresses,
                },
            )]
            .into(),
        )
        .validate()
        .is_ok()
    }
    #[test]
    fn names_and_mtu() {
        for n in [
            "",
            ".",
            "..",
            "name/1",
            "a:b",
            "bad name",
            "a\0b",
            "1234567890123456",
        ] {
            assert!(!check(n, None, vec![]));
        }
        for m in [0, 67, 65536] {
            assert!(!check("eth0", Some(m), vec![]));
        }
        for m in [None, Some(68), Some(65535)] {
            assert!(check("eth0", m, vec![]));
        }
    }
    #[test]
    fn unicast_unique_per_link() {
        let a = Address {
            ip: Ipv4Addr::new(192, 0, 2, 1),
            length: 24,
        };
        for ip in [
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::BROADCAST,
            Ipv4Addr::new(224, 0, 0, 1),
        ] {
            assert!(!check("eth0", None, vec![Address { ip, ..a }]));
        }
        assert!(!check("eth0", None, vec![Address { length: 33, ..a }]));
        assert!(!check("eth0", None, vec![a, Address { length: 32, ..a }]));
        assert!(check("eth0", None, vec![Address { length: 32, ..a }]));
    }
}

pub mod status;
