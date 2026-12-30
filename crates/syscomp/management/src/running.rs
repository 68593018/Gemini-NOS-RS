use nos_platform::config::tables::*;
use std::path::Path;

/// Bound handles only. No values or history are stored in Management.
pub struct Configuration {
    pub center: ConfigCenter,
    #[cfg(feature = "interface")]
    pub interfaces: ConfigTable<nos_model_interface::InterfaceConfigTable>,
    #[cfg(feature = "route")]
    pub routes: ConfigTable<nos_model_route::StaticRouteConfigTable>,
}

pub(crate) fn error(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

impl Configuration {
    pub fn open(path: &Path, limits: HistoryLimits) -> Result<Self, String> {
        Self::bind(path, limits, false)
    }
    pub fn product(path: &Path, limits: HistoryLimits) -> Result<Self, String> {
        Self::bind(path, limits, true)
    }
    fn bind(path: &Path, limits: HistoryLimits, bounded: bool) -> Result<Self, String> {
        let mut b = ConfigTables::default();
        b.history_limits(limits);
        #[cfg(feature = "interface")]
        let i = nos_interface::register_config(&mut b).map_err(error)?;
        #[cfg(feature = "route")]
        let r = nos_route::register_config(&mut b).map_err(error)?;
        let center = b
            .startup(path, |init| {
                if bounded {
                    #[cfg(feature = "interface")]
                    nos_interface::validate_capacity(init, &i)?;
                    #[cfg(feature = "route")]
                    nos_route::validate_capacity(init, &r)?;
                    let _ = init;
                }
                Ok(())
            })
            .map_err(error)?;
        Ok(Self {
            #[cfg(feature = "interface")]
            interfaces: center.table(&i).map_err(error)?,
            #[cfg(feature = "route")]
            routes: center.table(&r).map_err(error)?,
            center,
        })
    }
    pub fn version(&self) -> Result<u64, String> {
        self.center.with_running(|v| Ok(v.version())).map_err(error)
    }
    pub fn display(&self) -> Result<String, String> {
        self.center
            .with_running(|view| {
                Ok(format!(
                    "Running version={}\n{}",
                    view.version(),
                    self.lines(view, None)?.join("\n")
                ))
            })
            .map_err(error)
    }
    pub(crate) fn lines(
        &self,
        view: &Running<'_>,
        tx: Option<&Candidate>,
    ) -> Result<Vec<String>, ConfigError> {
        let mut rows = Vec::new();
        #[cfg(feature = "interface")]
        {
            let mut ports = std::collections::BTreeMap::new();
            view.for_each(&self.interfaces, |k, v| {
                ports.insert(k.clone(), v.clone());
            })?;
            if let Some(t) = tx {
                t.overrides(&self.interfaces, |k, v| {
                    if let Some(v) = v {
                        ports.insert(k.clone(), v.clone());
                    } else {
                        ports.remove(k);
                    }
                })?;
            }
            for (name, s) in ports {
                let base = format!("interface {name}");
                rows.push(base.clone());
                if let Some(a) = s.admin {
                    rows.push(format!(
                        "{base} {}",
                        if a == nos_model_interface::Admin::Up {
                            "no shutdown"
                        } else {
                            "shutdown"
                        }
                    ));
                }
                if let Some(m) = s.mtu {
                    rows.push(format!("{base} mtu {m}"));
                }
                for a in s.addresses {
                    rows.push(format!("{base} ip address {}/{}", a.ip, a.length));
                }
            }
        }
        #[cfg(feature = "route")]
        {
            let mut routes = std::collections::BTreeSet::new();
            view.for_each(&self.routes, |r, _| {
                routes.insert(*r);
            })?;
            if let Some(t) = tx {
                t.overrides(&self.routes, |k, v| {
                    if v.is_some() {
                        routes.insert(*k);
                    } else {
                        routes.remove(k);
                    }
                })?;
            }
            for r in routes {
                rows.push(format!(
                    "ip route {}/{} {}",
                    r.destination.network(),
                    r.destination.length(),
                    r.gateway
                ));
            }
        }
        let _ = (&mut rows, view, tx);
        Ok(rows)
    }
}
