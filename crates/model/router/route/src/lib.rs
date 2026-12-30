//! Canonical IPv4 routing keys and selected RIB entries.
use nos_contract::{TableSpec, Validate};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, net::Ipv4Addr};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "WirePrefix")]
pub struct Prefix {
    network: Ipv4Addr,
    length: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePrefix {
    network: Ipv4Addr,
    length: u8,
}
impl TryFrom<WirePrefix> for Prefix {
    type Error = &'static str;
    fn try_from(p: WirePrefix) -> Result<Self, Self::Error> {
        Self::new(p.network, p.length)
    }
}
impl nos_contract::PrefixKey for Prefix {
    const MAX_BITS: u16 = 32;

    fn prefix_len(&self) -> u16 {
        self.length.into()
    }

    fn bit_at(&self, index: u16) -> Option<bool> {
        (index < Self::MAX_BITS).then(|| u32::from(self.network) & (1 << (31 - index)) != 0)
    }
}

impl Prefix {
    /// Inclusive upper endpoint for an ordered walk of this network, even for /31 and /32.
    pub fn last_host(self) -> Self {
        Self {
            network: (u32::from(self.network) | !mask(self.length)).into(),
            length: 32,
        }
    }

    /// Host bits are cleared for both construction and persisted input.
    pub fn new(ip: Ipv4Addr, length: u8) -> Result<Self, &'static str> {
        if length > 32 {
            return Err("IPv4 prefix length exceeds 32");
        }
        Ok(Self {
            network: Ipv4Addr::from(u32::from(ip) & mask(length)),
            length,
        })
    }
    pub fn network(self) -> Ipv4Addr {
        self.network
    }
    pub fn length(self) -> u8 {
        self.length
    }
    pub fn contains(self, ip: Ipv4Addr) -> bool {
        u32::from(self.network) == u32::from(ip) & mask(self.length)
    }
    pub fn broadcast(self) -> Option<Ipv4Addr> {
        (self.length < 31).then(|| Ipv4Addr::from(u32::from(self.network) | !mask(self.length)))
    }
}
fn mask(length: u8) -> u32 {
    u32::MAX
        .checked_shl(32 - u32::from(length))
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticRoute {
    pub destination: Prefix,
    pub gateway: Ipv4Addr,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routes(pub Vec<StaticRoute>);
/// Every existing attribute participates in identity. Presence is the value.
pub struct StaticRouteConfigTable;
impl TableSpec for StaticRouteConfigTable {
    type Key = StaticRoute;
    type Entry = ();
    const NAME: &'static str = "route.static";
}
impl StaticRouteConfigTable {
    pub fn check(r: &StaticRoute, _: Option<&()>) -> Result<(), &'static str> {
        if matches!(r.gateway.octets()[0], 0 | 127 | 224..=255) {
            Err("invalid IPv4 gateway")
        } else {
            Ok(())
        }
    }
}
impl Validate for Routes {
    type Error = String;
    fn validate(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for r in &self.0 {
            if StaticRouteConfigTable::check(r, None).is_err() {
                return Err(format!("invalid IPv4 gateway {}", r.gateway));
            }
            if !seen.insert(*r) {
                return Err(format!("duplicate static route {r:?}"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Connected,
    Static,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextHop {
    pub gateway: Option<Ipv4Addr>,
    pub interface: String,
    pub index: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub destination: Prefix,
    pub source: Source,
    pub next_hop: NextHop,
}
pub struct RibTable;
impl TableSpec for RibTable {
    type Key = Prefix;
    type Entry = Entry;
    const NAME: &'static str = "IPv4 RIB";
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_and_length() {
        let ip = Ipv4Addr::new(192, 0, 2, 31);
        assert_eq!(Prefix::new(ip, 0).unwrap().network(), Ipv4Addr::UNSPECIFIED);
        assert_eq!(
            Prefix::new(ip, 24).unwrap().network(),
            Ipv4Addr::new(192, 0, 2, 0)
        );
        assert_eq!(Prefix::new(ip, 32).unwrap().network(), ip);
        assert!(Prefix::new(ip, 33).is_err());
        assert!(
            Prefix::try_from(WirePrefix {
                network: ip,
                length: 255
            })
            .is_err()
        );
    }
    #[test]
    fn gateway_validation_and_normalized_duplicates() {
        let r = StaticRoute {
            destination: Prefix::new(Ipv4Addr::UNSPECIFIED, 0).unwrap(),
            gateway: Ipv4Addr::new(192, 0, 2, 1),
        };
        for first in [0, 127, 224, 239, 240, 255] {
            assert!(
                Routes(vec![StaticRoute {
                    gateway: Ipv4Addr::new(first, 0, 0, 1),
                    ..r
                }])
                .validate()
                .is_err()
            );
        }
        assert!(Routes(vec![r]).validate().is_ok());
        assert!(
            Routes(vec![
                r,
                StaticRoute {
                    destination: Prefix::new(r.gateway, 0).unwrap(),
                    ..r
                }
            ])
            .validate()
            .is_err()
        );
        assert_eq!(RibTable::NAME, "IPv4 RIB");
    }
}
