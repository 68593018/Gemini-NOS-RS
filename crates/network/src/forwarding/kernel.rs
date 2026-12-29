use super::*;
use linux::Route;

pub const PROTOCOL: u8 = 242;
const MAIN: u32 = 254;
pub(super) type Owned = BTreeMap<Prefix, (Route, String)>;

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
    pub fn retain(&self, owned: &mut Owned) {
        owned.retain(|p, (r, name)| {
            self.links
                .get(&r.output.unwrap_or_default())
                .is_some_and(|l| l.name == *name)
                && self
                    .rows
                    .get(p)
                    .is_some_and(|rs| rs.iter().filter(|x| x.metric == r.metric).eq([&*r]))
        });
    }
    pub fn foreign(&self, p: &Prefix, owned: &Owned) -> bool {
        self.rows
            .get(p)
            .is_some_and(|rs| rs.iter().any(|r| owned.get(p).is_none_or(|(x, _)| x != r)))
    }
    pub fn confirm(&self, e: &Entry, owned: &Owned) -> Result<Confirmed, Application> {
        let p = &e.destination;
        if e.source == Source::Static && self.foreign(p, owned) {
            return Err(Application::Conflict);
        }
        if !self.active(e) {
            return Err(Application::Failed("output absent, changed or down".into()));
        }
        let rows = self
            .rows
            .get(p)
            .ok_or_else(|| Application::Failed("missing main route".into()))?;
        let [r] = rows.as_slice() else {
            return Err(Application::Conflict);
        };
        let ok = match e.source {
            Source::Static => owned.contains_key(p) && *r == path(e),
            Source::Connected => {
                r.supported
                    && r.protocol == 2
                    && r.scope == 253
                    && r.gateway.is_none()
                    && r.output == Some(e.next_hop.index)
            }
        };
        if !ok {
            return Err(Application::Conflict);
        }
        Ok(Confirmed {
            path: e.clone(),
            table: r.table,
            protocol: r.protocol,
            metric: r.metric.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nos_model::route::NextHop;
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
        let o = Owned::new();
        let p = e.destination;
        assert!(s.confirm(&e, &o).is_err());
        let mut r = path(&e);
        r.scope = 253;
        r.protocol = 2;
        r.metric = None;
        s.rows.insert(p, vec![r.clone()]);
        assert!(s.confirm(&e, &o).is_ok());
        r.output = Some(2);
        s.rows.get_mut(&p).unwrap().push(r.clone());
        assert_eq!(s.confirm(&e, &o), Err(Application::Conflict));
        s.rows.insert(p, vec![r]);
        assert_eq!(s.confirm(&e, &o), Err(Application::Conflict));
    }
    #[test]
    fn neither_protocol_nor_reused_ifindex_grants_ownership() {
        let (mut s, mut e) = fixture();
        e.source = Source::Static;
        e.next_hop.gateway = Some("192.0.2.1".parse().unwrap());
        let r = path(&e);
        let p = e.destination;
        s.rows.insert(p, vec![r.clone()]);
        assert!(s.foreign(&p, &Owned::new()));
        let mut o = Owned::from([(p, (r, "lo".into()))]);
        s.retain(&mut o);
        assert!(s.confirm(&e, &o).is_ok());
        s.links.get_mut(&1).unwrap().name = "other".into();
        s.retain(&mut o);
        assert!(o.is_empty());
    }
}
