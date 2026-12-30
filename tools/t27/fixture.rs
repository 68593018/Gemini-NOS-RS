// Test-only composition. Build the desired fixture on demand and stage its diff.
use nos_platform::config::tables::{
    ConfigCenter, ConfigError, ConfigTable, ConfigTables, HistoryLimits,
};
struct Center {
    center: ConfigCenter,
    interfaces: ConfigTable<nos_model_interface::InterfaceConfigTable>,
    routes: ConfigTable<nos_model_route::StaticRouteConfigTable>,
}
impl Center {
    fn open(path: Option<&std::path::Path>) -> Self {
        let mut b = ConfigTables::default();
        b.history_limits(HistoryLimits {
            records: 128,
            keys: 10000,
        });
        let i = nos_interface::register_config(&mut b).unwrap();
        let r = nos_route::register_config(&mut b).unwrap();
        let center = if let Some(path) = path {
            b.startup(path, |_| Ok(())).unwrap()
        } else {
            b.freeze().unwrap()
        };
        let interfaces = center.table(&i).unwrap();
        let routes = center.table(&r).unwrap();
        Self {
            center,
            interfaces,
            routes,
        }
    }
    fn new(value: Product) -> Self {
        let c = Self::open(None);
        c.set(value).unwrap();
        c
    }
    fn version(&self) -> u64 {
        self.center.with_running(|v| Ok(v.version())).unwrap()
    }
    fn value(&self) -> Product {
        let mut p = Product::default();
        self.center
            .with_running(|v| {
                v.for_each(&self.interfaces, |k, s| {
                    p.interfaces.0.insert(k.clone(), s.clone());
                })?;
                v.for_each(&self.routes, |k, _| p.routes.0.push(*k))
            })
            .unwrap();
        p
    }
    fn stage(&self, p: Product) -> Result<nos_platform::config::tables::Candidate, ConfigError> {
        let mut tx = self.center.begin();
        let old = self.value();
        for key in old
            .interfaces
            .0
            .keys()
            .filter(|k| !p.interfaces.0.contains_key(*k))
        {
            tx.edit(&self.interfaces, key.clone(), None)?;
        }
        for (k, s) in p.interfaces.0 {
            tx.edit(&self.interfaces, k, Some(s))?;
        }
        for key in old.routes.0 {
            if !p.routes.0.contains(&key) {
                tx.edit(&self.routes, key, None)?;
            }
        }
        for key in p.routes.0 {
            tx.edit(&self.routes, key, Some(()))?;
        }
        Ok(tx)
    }
    fn set(&self, p: Product) -> Result<u64, ConfigError> {
        let mut tx = self.stage(p)?;
        Ok(self.center.commit(&mut tx)?.version)
    }
}
fn edit(c: &Center, f: impl FnOnce(&mut Product)) -> u64 {
    let mut value = c.value();
    f(&mut value);
    c.set(value).unwrap()
}
