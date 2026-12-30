use super::*;
use linux::Route;

pub const PROTOCOL: u8 = 242;
const MAIN: u32 = 254;

pub(super) fn path(e: &Entry) -> Route {
    let p = e.destination;
    Route {
        destination: linux::Prefix::new(p.network(), p.length()).expect("validated prefix"),
        gateway: e.next_hop.gateway,
        output: Some(e.next_hop.index),
        table: MAIN,
        protocol: PROTOCOL,
        scope: 0,
        kind: 1,
        metric: Some(4242),
        supported: true,
    }
}

#[derive(Default)]
pub(super) struct Snapshot {
    pub rows: BTreeMap<Prefix, Vec<Route>>,
    pub links: BTreeMap<u32, linux::Link>,
}
impl Snapshot {
    pub async fn read(l: &mut Linux, stats: &mut Stats) -> linux::Result<Self> {
        stats.dumps += 1;
        let mut s = Self::default();
        for r in l.routes(Some(MAIN)).await? {
            let p = Prefix::new(r.destination.ip, r.destination.length())
                .map_err(linux::Error::Invalid)?;
            s.rows.entry(p).or_default().push(r);
        }
        for link in l.links().await? {
            s.links.insert(link.index, link);
        }
        Ok(s)
    }
    pub fn active(&self, e: &Entry) -> bool {
        self.links.get(&e.next_hop.index).is_some_and(|l| {
            l.name == e.next_hop.interface && l.admin_up && matches!(l.oper_state, Some(0 | 6))
        })
    }
    pub fn matches(&self, e: &Entry) -> bool {
        let r = path(e);
        self.links
            .get(&e.next_hop.index)
            .is_some_and(|l| l.name == e.next_hop.interface)
            && self
                .rows
                .get(&e.destination)
                .is_some_and(|rs| rs.iter().filter(|x| x.metric == r.metric).eq([&r]))
    }

    pub fn connected(&self, e: &Entry) -> Result<Confirmed, Application> {
        if !self.active(e) {
            return Err(Application::Failed("output absent, changed or down".into()));
        }
        let rows = self
            .rows
            .get(&e.destination)
            .ok_or_else(|| Application::Failed("missing main route".into()))?;
        let mut paths = rows
            .iter()
            .filter(|r| r.protocol == 2 && r.scope == 253 && r.gateway.is_none());
        let r = paths
            .next()
            .filter(|r| r.supported && r.output == Some(e.next_hop.index) && paths.next().is_none())
            .ok_or(Application::Conflict)?;
        Ok(Confirmed {
            path: e.clone(),
            table: r.table,
            protocol: r.protocol,
            metric: r.metric.unwrap_or_default(),
        })
    }
}

pub(super) fn confirmed(e: Entry) -> Confirmed {
    Confirmed {
        path: e,
        table: MAIN,
        protocol: PROTOCOL,
        metric: 4242,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nos_model_route::NextHop;
    fn fixture() -> (Snapshot, Entry) {
        let e = Entry {
            destination: Prefix::new("127.0.0.1".parse().unwrap(), 8).unwrap(),
            source: Source::Connected,
            next_hop: NextHop {
                gateway: None,
                interface: "lo".into(),
                index: 1,
            },
        };
        let mut s = Snapshot::default();
        s.links.insert(
            1,
            linux::Link {
                index: 1,
                name: "lo".into(),
                admin_up: true,
                oper_state: Some(0),
                mtu: 65536,
                mac: None,
            },
        );
        (s, e)
    }
    #[test]
    fn connected_needs_unique_matching_main_path() {
        let (mut s, e) = fixture();
        let p = e.destination;
        assert!(s.connected(&e).is_err());
        let mut r = path(&e);
        r.scope = 253;
        r.protocol = 2;
        r.metric = None;
        s.rows.insert(p, vec![r.clone()]);
        assert!(s.connected(&e).is_ok());
        r.output = Some(2);
        s.rows.get_mut(&p).unwrap().push(r.clone());
        assert_eq!(s.connected(&e), Err(Application::Conflict));
        s.rows.insert(p, vec![r]);
        assert_eq!(s.connected(&e), Err(Application::Conflict));
    }
    #[test]
    fn neither_protocol_nor_reused_ifindex_grants_ownership() {
        let (mut s, mut e) = fixture();
        e.source = Source::Static;
        e.next_hop.gateway = Some("192.0.2.1".parse().unwrap());
        let r = path(&e);
        let p = e.destination;
        s.rows.insert(p, vec![r.clone()]);
        // An exact row with our protocol is not an ownership record.
        let (_, table) = nos_route::create_rib();
        let (_, status) = nos_route::test_support::channel();
        let (_, inputs) = tokio::sync::watch::channel(Input { table, status });
        let (writer, fib) = create_fib();
        let (mut manager, _) =
            Manager::new(inputs, NonZeroUsize::MIN, writer, fib, || unreachable!()).unwrap();
        manager.verify(&s);
        assert!(manager.recovery.is_empty());
        manager.recovery.push(confirmed(e.clone()));
        manager.verify(&s);
        assert_eq!(manager.recovery.len(), 1);
        assert!(s.matches(&e));
        s.links.get_mut(&1).unwrap().name = "other".into();
        manager.verify(&s);
        assert!(manager.recovery.is_empty());
        assert!(!s.matches(&e));
    }
}
