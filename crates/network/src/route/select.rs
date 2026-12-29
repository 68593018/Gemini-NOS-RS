use super::{Decision, Reason, Rib};
use nos_model::{
    interface::{Admin, Oper, State},
    route::{Entry, NextHop, Prefix, Routes, Source, StaticRoute},
};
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

pub(super) fn calculate(
    rows: Vec<State>,
    routes: &Routes,
) -> (Rib, BTreeMap<StaticRoute, Decision>) {
    let mut paths = Paths::new();
    let mut local = BTreeSet::new();
    for row in rows {
        let active = row.admin == Admin::Up && matches!(row.oper, Oper::Up | Oper::Unknown);
        for a in row.addresses {
            local.insert(a.ip);
            if active && let Ok(p) = Prefix::new(a.ip, a.length) {
                paths
                    .entry(p)
                    .or_default()
                    .insert((row.name.clone(), row.index));
            }
        }
    }
    let mut rib = Rib::new();
    for (&destination, outputs) in &paths {
        if let Some((name, index)) = outputs.first() {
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
    let mut decisions = BTreeMap::new();
    // Connected entries are already installed. Static ties use numeric gateway order.
    let mut sorted = routes.0.clone();
    sorted.sort_unstable();
    for route in sorted {
        let destination = route.destination;
        let decision = match resolve(route.gateway, &local, &paths) {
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
    (rib, decisions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nos_model::interface::Address;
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
        assert_eq!(calculate(vec![r.clone()], &Routes::default()).0.len(), 1);
        for op in [
            Oper::Down,
            Oper::LowerLayerDown,
            Oper::Dormant,
            Oper::NotPresent,
            Oper::Testing,
            Oper::Other(7),
        ] {
            r.oper = op;
            assert!(calculate(vec![r.clone()], &Routes::default()).0.is_empty());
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
        let cfg = Routes(tests.iter().map(|(ip, _)| candidate(ip)).collect());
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
        let cfg = Routes(vec![route]);
        let (rib, _) = calculate(vec![a, b], &cfg);
        assert_eq!(rib[&route.destination].next_hop.index, 2);
    }
}
