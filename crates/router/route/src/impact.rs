//! Private dependencies only. Every configured gateway participates, even when unresolved.
use super::{Error, Prefix, StaticRoute, StaticRouteConfigTable, select::Topology};
use nos_model_interface::State;
use nos_platform::{config::tables::ConfigSubscription, data::SubscriptionUpdate};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::Ipv4Addr,
};

#[derive(Default)]
pub(super) struct Intent {
    pub routes: BTreeSet<StaticRoute>,
    gateways: BTreeSet<(Ipv4Addr, Prefix)>,
}

#[derive(Default)]
pub(super) struct Pending {
    pub full: bool,
    pub affected: BTreeSet<Prefix>,
    pub added: Vec<StaticRoute>,
    pub removed: Vec<StaticRoute>,
}

impl Intent {
    pub async fn refresh(
        &mut self,
        sub: &mut ConfigSubscription<StaticRouteConfigTable>,
        pending: &mut Pending,
    ) -> Result<u64, Error> {
        // Only capture owned keys under the Config read guard.
        let mut batch = Vec::new();
        match sub
            .next_with(|k, v| batch.push((*k, v.is_some())))
            .await
            .map_err(|_| Error::ConfigClosed)?
        {
            SubscriptionUpdate::Closed => Err(Error::ConfigClosed),
            SubscriptionUpdate::Changes { version, .. } => {
                for (r, add) in batch {
                    let key = (r.gateway, r.destination);
                    if add {
                        self.routes.insert(r);
                        pending.added.push(r);
                        self.gateways.insert(key);
                    } else {
                        self.routes.remove(&r);
                        self.gateways.remove(&key);
                        pending.removed.push(r);
                    }
                    pending.affected.insert(r.destination);
                }
                Ok(version)
            }
            SubscriptionUpdate::ResyncRequired => {
                let mut keys = Vec::new();
                let version = sub
                    .resync(|k, _| {
                        keys.push(*k);
                        Ok(())
                    })
                    .map_err(|_| Error::ConfigClosed)?;
                self.gateways = keys.iter().map(|r| (r.gateway, r.destination)).collect();
                self.routes = keys.into_iter().collect();
                pending.full = true;
                Ok(version)
            }
        }
    }

    fn covered(&self, network: Prefix, affected: &mut BTreeSet<Prefix>) {
        let low = (
            network.network(),
            Prefix::new(Ipv4Addr::UNSPECIFIED, 0).unwrap(),
        );
        let high = (
            network.last_host().network(),
            Prefix::new(Ipv4Addr::BROADCAST, 32).unwrap(),
        );
        affected.extend(self.gateways.range(low..=high).map(|&(_, p)| p));
    }

    pub fn topology_change(
        &self,
        old: &Topology,
        rows: &BTreeMap<String, State>,
        pending: &mut Pending,
    ) -> Topology {
        let new = Topology::from_rows(rows.values());
        if !pending.full {
            // Compare both directions to catch deletions, device renumbering and ties.
            for &p in old.paths.keys().chain(new.paths.keys()) {
                if old.paths.get(&p) != new.paths.get(&p) {
                    pending.affected.insert(p);
                    self.covered(p, &mut pending.affected);
                }
            }
            // Even a down interface can make a previously usable gateway local.
            for &ip in old.local.symmetric_difference(&new.local) {
                self.covered(Prefix::new(ip, 32).unwrap(), &mut pending.affected);
            }
        }
        new
    }
}

#[derive(Default)]
pub(super) struct Interfaces {
    rows: BTreeMap<String, State>,
    pub topology: Topology,
    version: Option<u64>,
    pub batch: Option<(Vec<String>, u64)>,
}

impl Interfaces {
    pub fn refresh(
        &mut self,
        input: &super::Input,
        changes: &mut nos_platform::data::Subscription<super::InterfaceTable>,
        intent: &Intent,
        pending: &mut Pending,
    ) -> Result<u64, Error> {
        let batch = self.batch.take();
        if !pending.full {
            if let Some((keys, version)) = batch {
                // A second write after next() may include other keys. Never label a
                // partial read with a newer version. Rebase the interface snapshot below.
                let mut patch = Vec::new();
                let actual = input
                    .table
                    .with_entries(&keys, |k, row| patch.push((k.clone(), row.cloned())))?;
                if actual == version {
                    for (key, value) in patch {
                        if let Some(row) = value {
                            self.rows.insert(key, row);
                        } else {
                            self.rows.remove(&key);
                        }
                    }
                    self.topology = intent.topology_change(&self.topology, &self.rows, pending);
                    self.version = Some(actual);
                    return Ok(actual);
                }
            } else if let Some(v) = self.version
                && v == input.table.version()?
            {
                return Ok(v);
            }
        }
        // Startup, recovery, overflow, or Config won select with pending interface
        // writes. In the latter case only changed dependencies are recomputed.
        let mut snapshot = Vec::new();
        let version = changes.resync(|k, row| snapshot.push((k.clone(), row.clone())))?;
        self.rows = snapshot.into_iter().collect();
        self.topology = intent.topology_change(&self.topology, &self.rows, pending);
        self.version = Some(version);
        Ok(version)
    }
}
