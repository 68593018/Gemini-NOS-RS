use super::{Decision, Reason, Rib};
use nos_model_interface::{Admin, Oper, State};
use nos_model_route::{Entry, NextHop, Prefix, Source, StaticRoute};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::Ipv4Addr,
};

type Paths = BTreeMap<Prefix, BTreeSet<(String, u32)>>;

fn resolve(
    gateway: Ipv4Addr,
    local: &BTreeSet<Ipv4Addr>,
    paths: &Paths,
) -> Result<NextHop, Reason> {
    if local.contains(&gateway) {
        return Err(Reason::Local);
    }
    let (prefix, outputs) = paths
        .iter()
        .filter(|(p, _)| p.contains(gateway))
        .max_by_key(|(p, _)| p.length())
        .ok_or(Reason::Unreachable)?;
    if prefix.broadcast() == Some(gateway) {
        return Err(Reason::Broadcast);
    }
    if prefix.length() < 31 && prefix.network() == gateway {
        return Err(Reason::Network);
    }
    if outputs.len() != 1 {
        return Err(Reason::Ambiguous);
    }
    let (name, index) = outputs.first().ok_or(Reason::Unreachable)?;
    Ok(NextHop {
        gateway: Some(gateway),
        interface: name.clone(),
        index: *index,
    })
}

#[derive(Default)]
pub(super) struct Topology {
    pub(super) paths: Paths,
    pub(super) local: BTreeSet<Ipv4Addr>,
}

impl Topology {
    pub(super) fn from_rows<'a>(rows: impl Iterator<Item = &'a State>) -> Self {
        let mut paths = Paths::new();
        let mut local = BTreeSet::new();
        for row in rows {
            let active = row.admin == Admin::Up && matches!(row.oper, Oper::Up | Oper::Unknown);
            for a in &row.addresses {
                local.insert(a.ip);
                if active && let Ok(p) = Prefix::new(a.ip, a.length) {
                    paths
                        .entry(p)
                        .or_default()
                        .insert((row.name.clone(), row.index));
                }
            }
        }

        Self { paths, local }
    }

    fn connected(&self, destination: Prefix, rib: &mut Rib) {
        if let Some((name, index)) = self.paths.get(&destination).and_then(BTreeSet::first) {
            rib.insert(
                destination,
                Entry {
                    destination,
                    source: Source::Connected,
                    next_hop: NextHop {
                        gateway: None,
                        interface: name.clone(),
                        index: *index,
                    },
                },
            );
        }
    }

    fn consider(
        &self,
        route: StaticRoute,
        rib: &mut Rib,
        decisions: &mut BTreeMap<StaticRoute, Decision>,
    ) {
        let destination = route.destination;
        let decision = match resolve(route.gateway, &self.local, &self.paths) {
            Err(reason) => Decision::Unresolved(reason),
            Ok(hop) => match rib.entry(destination) {
                std::collections::btree_map::Entry::Occupied(_) => Decision::NotSelected(hop),
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(Entry {
                        destination,
                        source: Source::Static,
                        next_hop: hop.clone(),
                    });
                    Decision::Selected(hop)
                }
            },
        };
        decisions.insert(route, decision);
    }

    // Connected wins. Within a destination the ordered set visits numeric gateways.
    pub(super) fn select(
        &self,
        routes: &BTreeSet<StaticRoute>,
        affected: Option<&BTreeSet<Prefix>>,
    ) -> (Rib, BTreeMap<StaticRoute, Decision>) {
        let mut rib = Rib::new();
        let mut decisions = BTreeMap::new();
        if let Some(keys) = affected {
            for &destination in keys {
                self.connected(destination, &mut rib);
                let at = |gateway| StaticRoute {
                    destination,
                    gateway,
                };
                for &route in routes.range(at(Ipv4Addr::UNSPECIFIED)..=at(Ipv4Addr::BROADCAST)) {
                    self.consider(route, &mut rib, &mut decisions);
                }
            }
        } else {
            for &p in self.paths.keys() {
                self.connected(p, &mut rib);
            }
            for &route in routes {
                self.consider(route, &mut rib, &mut decisions);
            }
        }
        (rib, decisions)
    }
}

#[cfg(test)]
pub(super) fn calculate(
    rows: Vec<State>,
    routes: &BTreeSet<StaticRoute>,
) -> (Rib, BTreeMap<StaticRoute, Decision>) {
    Topology::from_rows(rows.iter()).select(routes, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nos_model_interface::Address;
    fn row(name: &str, index: u32, ip: &str, length: u8) -> State {
        State {
            name: name.into(),
            index,
            admin: Admin::Up,
            oper: Oper::Unknown,
            mtu: 1500,
            mac: None,
            addresses: [Address {
                ip: ip.parse().unwrap(),
                length,
            }]
            .into(),
        }
    }
    fn candidate(ip: &str) -> StaticRoute {
        StaticRoute {
            destination: Prefix::new(Ipv4Addr::UNSPECIFIED, 0).unwrap(),
            gateway: ip.parse().unwrap(),
        }
    }
    #[test]
    fn unusable_and_unknown_oper() {
        let mut r = row("lo", 1, "127.0.0.1", 8);
        assert_eq!(calculate(vec![r.clone()], &BTreeSet::new()).0.len(), 1);
        for op in [
            Oper::Down,
            Oper::LowerLayerDown,
            Oper::Dormant,
            Oper::NotPresent,
            Oper::Testing,
            Oper::Other(7),
        ] {
            r.oper = op;
            assert!(calculate(vec![r.clone()], &BTreeSet::new()).0.is_empty());
        }
    }
    #[test]
    fn ambiguous_local_broadcast_and_network() {
        let a = row("z", 7, "192.0.2.1", 24);
        let b = row("a", 9, "192.0.2.3", 24);
        let tests = [
            ("192.0.2.1", Reason::Local),
            ("192.0.2.255", Reason::Broadcast),
            ("192.0.2.0", Reason::Network),
            ("192.0.2.2", Reason::Ambiguous),
            ("203.0.113.7", Reason::Unreachable),
        ];
        let cfg = tests.iter().map(|(ip, _)| candidate(ip)).collect();
        let first = calculate(vec![a.clone(), b.clone()], &cfg);
        assert_eq!(first, calculate(vec![b, a.clone()], &cfg));
        for (ip, reason) in tests {
            assert_eq!(first.1[&candidate(ip)], Decision::Unresolved(reason));
        }
        assert_eq!(first.0.values().next().unwrap().next_hop.interface, "a");
        let (rib, _) = calculate(vec![a], &cfg);
        assert_eq!(rib.len(), 2);
        assert!(rib.values().all(|e| e.next_hop.interface == "z"));
    }
    #[test]
    fn direct_longest_match_and_point_to_point() {
        let a = row("wide", 1, "192.0.2.8", 24);
        let b = row("narrow", 2, "192.0.2.3", 31);
        let route = candidate("192.0.2.2");
        let cfg = BTreeSet::from([route]);
        let (rib, _) = calculate(vec![a, b], &cfg);
        assert_eq!(rib[&route.destination].next_hop.index, 2);
    }
}
