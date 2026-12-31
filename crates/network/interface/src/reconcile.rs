use super::*;
use nos_model_interface::{Admin, Oper, Settings};
use nos_platform::linux::{Link, Prefix};

fn state(l: Link) -> State {
    State {
        name: l.name,
        index: l.index,
        admin: if l.admin_up { Admin::Up } else { Admin::Down },
        oper: match l.oper_state.unwrap_or_default() {
            0 => Oper::Unknown,
            1 => Oper::NotPresent,
            2 => Oper::Down,
            3 => Oper::LowerLayerDown,
            4 => Oper::Testing,
            5 => Oper::Dormant,
            6 => Oper::Up,
            n => Oper::Other(n),
        },
        mtu: l.mtu,
        mac: l.mac,
        addresses: BTreeSet::new(),
    }
}
fn address(p: Prefix) -> Address {
    Address {
        ip: p.ip,
        length: p.length(),
    }
}
fn same_subnet(a: Address, b: Address) -> bool {
    a.length == b.length
        && (u32::from(a.ip) ^ u32::from(b.ip)).leading_zeros() >= u32::from(a.length)
}
fn satisfies(row: &State, s: &Settings) -> bool {
    s.admin.is_none_or(|a| a == row.admin)
        && s.mtu.is_none_or(|m| m == row.mtu)
        && s.addresses.iter().all(|a| row.addresses.contains(a))
}
// Ownership is ordered by configuration key. Never scan other ports on a retry.
fn port<'a>(set: &'a BTreeSet<Owned>, name: &str) -> impl Iterator<Item = &'a Owned> {
    let start = Address {
        ip: std::net::Ipv4Addr::UNSPECIFIED,
        length: 0,
    };
    let end = Address {
        ip: std::net::Ipv4Addr::BROADCAST,
        length: 32,
    };
    set.range((name.to_owned(), 0, start)..=(name.to_owned(), u32::MAX, end))
}
impl Manager {
    fn forget(&mut self, name: &str) {
        for set in [&mut self.owned, &mut self.uncertain] {
            let keys: Vec<_> = port(set, name).cloned().collect();
            for key in keys {
                set.remove(&key);
            }
        }
    }
    pub(super) fn observe(&mut self, e: Event) -> linux::Result<()> {
        match e {
            Event::LinkDeleted(l) => {
                if let Some(name) = self.names.remove(&l.index) {
                    self.forget(&name);
                    self.retry.insert(name.clone());
                    if let Some(row) = self.observed.remove(&name) {
                        for a in row.addresses {
                            self.secondary.remove(&(l.index, a));
                        }
                    }
                    self.dirty.insert(name);
                }
            }
            Event::LinkUpsert(l) => {
                let mut row = state(l);
                let name = row.name.clone();
                if self
                    .observed
                    .get(&name)
                    .is_some_and(|old| old.index != row.index)
                {
                    return Err(linux::Error::Resync("link identity conflict".into()));
                }
                if let Some(old) = self.names.insert(row.index, name.clone()) {
                    if old != name {
                        self.forget(&old);
                        self.dirty.insert(old.clone());
                    }
                    if let Some(previous) = self.observed.remove(&old) {
                        row.addresses = previous.addresses;
                    }
                }
                self.observed.insert(name.clone(), row);
                self.dirty.insert(name);
            }
            Event::AddressAdded(a) | Event::AddressDeleted(a) => {
                let name = self
                    .names
                    .get(&a.index)
                    .ok_or_else(|| linux::Error::Resync("unknown address index".into()))?;
                let p = address(a.prefix);
                let row = self.observed.get_mut(name).expect("indexed link");
                self.secondary.remove(&(a.index, p));
                if matches!(e, Event::AddressDeleted(_)) {
                    row.addresses.remove(&p);
                    let key = (name.clone(), a.index, p);
                    self.owned.remove(&key);
                    self.uncertain.remove(&key);
                } else {
                    row.addresses.insert(p);
                    if a.secondary {
                        self.secondary.insert((a.index, p));
                    }
                }
                self.dirty.insert(name.clone());
            }
            Event::RouteUpsert(_) | Event::RouteDeleted(_) => {}
        }
        Ok(())
    }
    pub(super) fn drain(&mut self, events: &mut Events) -> linux::Result<()> {
        for _ in 0..512 {
            let Some(e) = events.try_recv()? else {
                return Ok(());
            };
            self.observe(e)?;
        }
        Err(linux::Error::Resync("event backlog".into()))
    }
    pub(super) async fn discover(&mut self, (linux, events): &mut Sockets) -> linux::Result<()> {
        for _ in 0..8 {
            let mut names = BTreeMap::new();
            let mut rows = Rows::new();
            for l in linux.links().await? {
                names.insert(l.index, l.name.clone());
                rows.insert(l.name.clone(), state(l));
            }
            let mut dirty = false;
            self.secondary.clear();
            for a in linux.addresses(None).await? {
                if let Some(row) = names.get(&a.index).and_then(|n| rows.get_mut(n)) {
                    let p = address(a.prefix);
                    row.addresses.insert(p);
                    if a.secondary {
                        self.secondary.insert((a.index, p));
                    }
                } else {
                    dirty = true;
                }
            }
            // Never replay events older than a dump over its result.
            for i in 0..512 {
                if events.try_recv()?.is_none() {
                    break;
                }
                dirty = true;
                if i == 511 {
                    return Err(linux::Error::Resync("event backlog".into()));
                }
            }
            if !dirty {
                self.uncertain.retain(|(n, i, a)| {
                    rows.get(n)
                        .is_some_and(|s| s.index == *i && s.addresses.contains(a))
                });
                self.names = names;
                self.dirty.extend(rows.keys().cloned());
                self.observed = rows;
                return Ok(());
            }
        }
        Err(linux::Error::Resync("unstable interface dump".into()))
    }
    fn outcome(&mut self, name: &str, result: linux::Result<()>) -> linux::Result<bool> {
        self.status.send_modify(|s| s.writes += 1);
        match result {
            Ok(()) => Ok(true),
            Err(
                e
                @ (linux::Error::Connection(_) | linux::Error::Resync(_) | linux::Error::Parse(_)),
            ) => Err(e),
            Err(e) => {
                self.failures
                    .entry(name.to_owned())
                    .or_insert_with(|| e.to_string());
                Ok(false)
            }
        }
    }

    pub(super) async fn apply(
        &mut self,
        (linux, events): &mut Sockets,
        r: &Intent,
        name: &String,
    ) -> linux::Result<()> {
        let desired = r.ports.0.get(name);
        let Some(row) = self.observed.get(name) else {
            return Ok(());
        };
        let i = row.index;
        let mut obsolete: Vec<_> = port(&self.owned, name)
            .filter(|(_, _, a)| !desired.is_some_and(|s| s.addresses.contains(a)))
            .map(|t| t.2)
            .collect();
        obsolete.sort_by_key(|a| !self.secondary.contains(&(i, *a)));
        // Removing the last IPv4 address can silently flush gateway routes.
        // Install independent prefixes first. A replacement in the same
        // subnet would become a secondary and block safe primary deletion.
        let mut early = BTreeSet::new();
        if let Some(s) = desired.filter(|_| !obsolete.is_empty()) {
            for a in &s.addresses {
                if obsolete.iter().any(|old| same_subnet(*old, *a)) {
                    continue;
                }
                early.insert(*a);
                self.ensure_address(linux, events, name, i, *a).await?;
            }
        }
        for a in obsolete {
            if !self.owned.contains(&(name.clone(), i, a)) {
                continue;
            }
            self.outcome(
                name,
                linux.delete_address(i, Prefix::new(a.ip, a.length)?).await,
            )?;
            self.drain(events)?;
        }
        let Some(s) = desired else { return Ok(()) };
        let Some(actual) = self.observed.get(name).filter(|row| row.index == i) else {
            return Ok(());
        };
        let mtu = s.mtu.filter(|m| *m != actual.mtu);
        if let Some(a) = s.admin.filter(|a| *a != actual.admin) {
            self.outcome(name, linux.set_up(i, a == Admin::Up).await)?;
        }
        if let Some(m) = mtu {
            self.outcome(name, linux.set_mtu(i, m).await)?;
        }
        self.drain(events)?;
        for a in &s.addresses {
            if !early.contains(a) {
                self.ensure_address(linux, events, name, i, *a).await?;
            }
        }
        Ok(())
    }

    async fn ensure_address(
        &mut self,
        linux: &mut Linux,
        events: &mut Events,
        name: &str,
        i: u32,
        a: Address,
    ) -> linux::Result<()> {
        if self
            .observed
            .get(name)
            .is_some_and(|row| row.index == i && !row.addresses.contains(&a))
        {
            if self.outcome(
                name,
                linux.add_address(i, Prefix::new(a.ip, a.length)?).await,
            )? {
                self.owned.insert((name.to_owned(), i, a));
            }
            self.drain(events)?;
        }
        Ok(())
    }
    pub(super) fn confirm(&mut self, r: &Intent, keys: Keys) -> Result<(), Error> {
        self.publish(&keys)?;
        let mut results = Vec::new();
        for name in keys {
            let desired = r.ports.0.get(&name);
            let obsolete = |(_, _, a): &Owned| !desired.is_some_and(|s| s.addresses.contains(a));
            let app = if port(&self.owned, &name).any(obsolete) {
                Some(Application::Failed(
                    self.reason(&name, "address removal incomplete"),
                ))
            } else if port(&self.uncertain, &name).any(obsolete) {
                Some(Application::Failed(
                    "address retained after loss of ownership evidence".into(),
                ))
            } else {
                desired.map(|s| match self.observed.get(&name) {
                    None => Application::Failed("interface absent".into()),
                    Some(row) if satisfies(row, s) => Application::Applied,
                    Some(_) => Application::Failed(self.reason(&name, "kernel state differs")),
                })
            };
            if !matches!(app, Some(Application::Failed(_))) {
                self.failures.remove(&name);
                self.retry.remove(&name);
            } else if self.failures.contains_key(&name) || !self.observed.contains_key(&name) {
                self.retry.insert(name.clone());
            }
            results.push((name, app));
        }
        self.status.send_modify(|s| {
            s.sync = SyncState::Ready;
            s.version = Some(r.version);
            for (name, app) in results {
                if let Some(a) = app {
                    s.applications.insert(name, a);
                } else {
                    s.applications.remove(&name);
                }
            }
        });
        Ok(())
    }
    fn reason(&self, name: &str, fallback: &str) -> String {
        self.failures
            .get(name)
            .cloned()
            .unwrap_or_else(|| fallback.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nos_platform::{
        config::tables::ConfigTables,
        data::{Table, share_table},
    };
    fn link(oper_state: Option<u8>) -> Link {
        Link {
            name: "test0".into(),
            index: 42,
            admin_up: true,
            mtu: 1500,
            mac: None,
            oper_state,
        }
    }
    #[test]
    fn admin_is_independent_of_oper() {
        for (code, expected) in [
            (None, Oper::Unknown),
            (Some(0), Oper::Unknown),
            (Some(2), Oper::Down),
            (Some(3), Oper::LowerLayerDown),
            (Some(5), Oper::Dormant),
            (Some(6), Oper::Up),
            (Some(42), Oper::Other(42)),
        ] {
            let row = state(link(code));
            assert_eq!(row.admin, Admin::Up);
            assert_eq!(row.oper, expected);
        }
    }
    #[test]
    fn duplicate_events_do_not_republish_or_transfer_ownership() {
        let (w, r) = share_table(Table::<InterfaceTable>::new());
        let mut b = ConfigTables::default();
        let i = register_config(&mut b).unwrap();
        let c = b.freeze().unwrap();
        let (mut m, q) = Manager::new(
            c.table(&i)
                .unwrap()
                .subscribe(1.try_into().unwrap())
                .unwrap(),
            w,
            r.clone(),
            || unreachable!(),
        )
        .unwrap();

        for _ in 0..2 {
            m.observe(Event::LinkUpsert(link(None))).unwrap();
            let keys = std::mem::take(&mut m.dirty);
            m.confirm(&Intent::default(), keys).unwrap();
        }
        assert_eq!(q.report().updates, 1);
        assert_eq!(r.version().unwrap(), 1);
        let a = Address {
            ip: "192.0.2.1".parse().unwrap(),
            length: 24,
        };
        m.owned.insert(("test0".into(), 42, a));
        m.observe(Event::LinkDeleted(link(None))).unwrap();
        m.observe(Event::LinkUpsert(link(None))).unwrap();
        assert!(m.owned.is_empty());
    }
}
