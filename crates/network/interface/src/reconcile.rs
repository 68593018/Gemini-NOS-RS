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
fn satisfies(row: &State, s: &Settings) -> bool {
    s.admin.is_none_or(|a| a == row.admin)
        && s.mtu.is_none_or(|m| m == row.mtu)
        && s.addresses.iter().all(|a| row.addresses.contains(a))
}
impl Manager {
    // Events invalidate observations, they never overwrite a newer dump.
    pub(super) fn observe(&mut self, e: Event) -> bool {
        match e {
            Event::LinkDeleted(l) => self.owned.retain(|(_, i, _)| *i != l.index),
            Event::LinkUpsert(l) => self.owned.retain(|(n, i, _)| *i != l.index || n == &l.name),
            Event::AddressDeleted(a) => self
                .owned
                .retain(|(_, i, p)| *i != a.index || *p != address(a.prefix)),
            Event::AddressAdded(_) => {}
            Event::RouteUpsert(_) | Event::RouteDeleted(_) => return false,
        }
        true
    }
    pub(super) async fn discover(&mut self, (linux, events): &mut Sockets) -> linux::Result<Rows> {
        for _ in 0..8 {
            let mut rows = Rows::new();
            let mut names = BTreeMap::new();
            for link in linux.links().await? {
                names.insert(link.index, link.name.clone());
                rows.insert(link.name.clone(), state(link));
            }
            let mut dirty = false;
            self.secondary.clear();
            for a in linux.addresses(None).await? {
                if let Some(s) = names.get(&a.index).and_then(|n| rows.get_mut(n)) {
                    let p = address(a.prefix);
                    s.addresses.insert(p);
                    if a.secondary {
                        self.secondary.insert((a.index, p));
                    }
                } else {
                    dirty = true
                }
            }
            // Yield once so readiness arriving during the dump can be observed.
            tokio::task::yield_now().await;
            for i in 0..512 {
                tokio::select! {
                    biased;
                    ev = events.recv() => dirty |= self.observe(ev?),
                    _ = std::future::ready(()) => break,
                }
                if i == 511 {
                    return Err(linux::Error::Resync("event backlog".into()));
                }
            }
            if !dirty {
                self.owned.retain(|(name, i, a)| {
                    rows.get(name)
                        .is_some_and(|s| s.index == *i && s.addresses.contains(a))
                });
                return Ok(rows);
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
        sockets: &mut Sockets,
        r: &Intent,
        rows: Rows,
    ) -> linux::Result<Rows> {
        let linux = &mut sockets.0;
        let desired = &r.ports.0;
        let mut obsolete: Vec<_> = self
            .owned
            .iter()
            .filter(|(name, _, a)| !desired.get(name).is_some_and(|s| s.addresses.contains(a)))
            .cloned()
            .collect();
        obsolete.sort_by_key(|(_, i, a)| !self.secondary.contains(&(*i, *a)));
        for key in obsolete {
            let (name, i, a) = &key;
            if self.outcome(
                name,
                linux.delete_address(*i, Prefix::new(a.ip, a.length)?).await,
            )? {
                self.owned.remove(&key);
            }
        }
        for (name, s) in desired {
            let Some(actual) = rows.get(name) else {
                self.failures
                    .insert(name.clone(), "interface absent".into());
                continue;
            };
            let i = actual.index;
            if let Some(a) = s.admin.filter(|a| *a != actual.admin) {
                self.outcome(name, linux.set_up(i, a == Admin::Up).await)?;
            }
            if let Some(m) = s.mtu.filter(|m| *m != actual.mtu) {
                self.outcome(name, linux.set_mtu(i, m).await)?;
            }
            for a in &s.addresses {
                if !actual.addresses.contains(a)
                    && self.outcome(
                        name,
                        linux.add_address(i, Prefix::new(a.ip, a.length)?).await,
                    )?
                {
                    self.owned.insert((name.clone(), i, *a));
                }
            }
        }
        self.discover(sockets).await
    }
    pub(super) fn confirm(&mut self, r: &Intent, rows: Rows) -> Result<(), Error> {
        self.publish(rows)?;
        let mut applications = BTreeMap::new();
        let desired = &r.ports.0;
        for (name, s) in desired {
            let result = match self.published.get(name) {
                None => Application::Failed("interface absent".into()),
                Some(row) if satisfies(row, s) => Application::Applied,
                Some(_) => Application::Failed(self.reason(name, "kernel state differs")),
            };
            applications.insert(name.clone(), result);
        }
        self.uncertain.retain(|(name, index, a)| {
            self.published
                .get(name)
                .is_some_and(|s| s.index == *index && s.addresses.contains(a))
        });
        for (name, _, a) in &self.uncertain {
            if !desired.get(name).is_some_and(|s| s.addresses.contains(a)) {
                applications.insert(
                    name.clone(),
                    Application::Failed("address retained after loss of ownership evidence".into()),
                );
            }
        }
        for (name, _, a) in &self.owned {
            if !desired.get(name).is_some_and(|s| s.addresses.contains(a)) {
                applications.insert(
                    name.clone(),
                    Application::Failed(self.reason(name, "address removal incomplete")),
                );
            }
        }
        self.failures
            .retain(|n, _| matches!(applications.get(n), Some(Application::Failed(_))));
        self.status.send_modify(|s| {
            s.sync = SyncState::Ready;
            s.applications = applications;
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
        let rows: Rows = [("test0".into(), state(link(None)))].into();
        for _ in 0..2 {
            assert!(m.observe(Event::LinkUpsert(link(None))));
            m.confirm(&Intent::default(), rows.clone()).unwrap();
        }
        assert_eq!(q.report().updates, 1);
        assert_eq!(r.version().unwrap(), 1);
        let a = Address {
            ip: "192.0.2.1".parse().unwrap(),
            length: 24,
        };
        m.owned.insert(("test0".into(), 42, a));
        m.observe(Event::LinkDeleted(link(None)));
        m.observe(Event::LinkUpsert(link(None)));
        assert!(m.owned.is_empty());
    }
}
