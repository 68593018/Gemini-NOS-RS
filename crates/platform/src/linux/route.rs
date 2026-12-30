use super::{Error, Linux, Prefix, Result};
use rtnetlink::{
    RouteMessageBuilder,
    packet_core::{NLM_F_CREATE, NLM_F_EXCL, NLM_F_REPLACE},
    packet_route::{
        AddressFamily, RouteNetlinkMessage as Msg,
        route::{RouteAddress, RouteAttribute as Attr, RouteFlags, RouteMessage, RouteType},
    },
};
use std::net::Ipv4Addr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub destination: Prefix,
    pub gateway: Option<Ipv4Addr>,
    pub output: Option<u32>,
    pub table: u32,
    pub protocol: u8,
    pub scope: u8,
    pub kind: u8,
    pub metric: Option<u32>,
    /// False for non-unicast, multipath or unrepresented forwarding attributes.
    pub supported: bool,
}
impl Route {
    pub(super) fn parse(m: RouteMessage) -> Result<Self> {
        let h = m.header;
        let mut r = Self {
            destination: Prefix::new(Ipv4Addr::UNSPECIFIED, h.destination_prefix_length)?,
            gateway: None,
            output: None,
            table: h.table.into(),
            protocol: h.protocol.into(),
            scope: h.scope.into(),
            kind: h.kind.into(),
            metric: None,
            supported: h.kind == RouteType::Unicast
                && h.tos == 0
                && h.source_prefix_length == 0
                && (h.flags - RouteFlags::Linkdown).is_empty(),
        };
        let mut preferred_source = false;
        for a in m.attributes {
            match a {
                Attr::Destination(RouteAddress::Inet(v)) => r.destination.ip = v,
                Attr::Gateway(RouteAddress::Inet(v)) => r.gateway = Some(v),
                Attr::Oif(i) => r.output = Some(i),
                Attr::Table(t) => r.table = t,
                Attr::Priority(p) => r.metric = Some(p),
                Attr::PrefSource(_) => preferred_source = true,
                Attr::CacheInfo(_) => {}
                _ => r.supported = false,
            }
        }
        if preferred_source && r.gateway.is_some() {
            r.supported = false;
        }
        Ok(r)
    }
    fn message(&self) -> Result<RouteMessage> {
        let p = self.destination;
        if !self.supported
            || self.kind != 1
            || self.table == 0
            || self.protocol == 0
            || self.scope == 255
            || p.network() != p.ip
            || self.output == Some(0)
            || self.gateway == Some(Ipv4Addr::UNSPECIFIED)
            || (self.gateway.is_none() && self.output.is_none())
        {
            return Err(Error::Invalid(
                "require explicit table, protocol, scope and unicast path with canonical destination",
            ));
        }
        let mut b = RouteMessageBuilder::<Ipv4Addr>::new()
            .table_id(self.table)
            .protocol(self.protocol.into())
            .scope(self.scope.into())
            .kind(RouteType::Unicast);
        if p.length != 0 {
            b = b.destination_prefix(p.ip, p.length)
        }
        if let Some(g) = self.gateway {
            b = b.gateway(g)
        }
        if let Some(i) = self.output {
            b = b.output_interface(i)
        }
        if let Some(n) = self.metric {
            b = b.priority(n)
        }
        Ok(b.build())
    }
}
impl Linux {
    pub async fn routes(&mut self, table: Option<u32>) -> Result<Vec<Route>> {
        let mut msg = RouteMessage::default();
        msg.header.address_family = AddressFamily::Inet;
        let mut result = Vec::new();
        for m in self.dump(Msg::GetRoute(msg)).await? {
            let Msg::NewRoute(m) = m else {
                return Err(Error::Parse("expected route".into()));
            };
            if m.header.address_family == AddressFamily::Inet {
                let r = Route::parse(m)?;
                if table.is_none_or(|t| r.table == t) {
                    result.push(r)
                }
            }
        }
        Ok(result)
    }
    pub async fn add_route(&mut self, r: &Route) -> Result<()> {
        self.change(Msg::NewRoute(r.message()?), NLM_F_CREATE | NLM_F_EXCL)
            .await
    }
    // Omitted metric is Linux priority zero, never a wildcard for this API.
    async fn existing(&mut self, r: &Route) -> Result<Route> {
        let mut matches = self.routes(Some(r.table)).await?.into_iter().filter(|x| {
            x.destination == r.destination
                && x.metric.unwrap_or_default() == r.metric.unwrap_or_default()
        });
        let x = matches.next().ok_or(Error::NotFound(None))?;
        if matches.next().is_some() || !x.supported || x.protocol != r.protocol {
            return Err(Error::Invalid("ambiguous, unsupported or foreign route"));
        }
        Ok(x)
    }
    /// Replace an existing unique prefix/metric with the same protocol.
    /// Callers must serialize writers for that key, Linux has no atomic owner check.
    pub async fn replace_route(&mut self, r: &Route) -> Result<()> {
        let m = r.message()?;
        self.existing(r).await?;
        self.change(Msg::NewRoute(m), NLM_F_REPLACE).await
    }
    pub async fn delete_route(&mut self, r: &Route) -> Result<()> {
        r.message()?;
        let x = self.existing(r).await?;
        if x.scope != r.scope
            || x.gateway != r.gateway
            || r.output.is_some_and(|i| Some(i) != x.output)
        {
            return Err(Error::NotFound(None));
        }
        self.change(Msg::DelRoute(x.message()?), 0).await
    }
}

impl Linux {
    /// Direct, non-creating replacement. Caller must already control the
    /// destination/priority in this table. Linux does not compare old owners.
    pub async fn replace_gateway_path(&mut self, r: &Route) -> Result<()> {
        if r.gateway.is_none() || r.output.is_none() || r.metric.unwrap_or_default() == 0 {
            return Err(Error::Invalid(
                "require gateway, interface and nonzero metric",
            ));
        }
        self.change(Msg::NewRoute(r.message()?), NLM_F_REPLACE)
            .await
    }

    /// Exact delete. Linux matches protocol, priority, gateway and OIF.
    pub async fn delete_gateway_path(&mut self, r: &Route) -> Result<()> {
        if r.gateway.is_none() || r.output.is_none() || r.metric.unwrap_or_default() == 0 {
            return Err(Error::Invalid(
                "require gateway, interface and nonzero metric",
            ));
        }
        self.change(Msg::DelRoute(r.message()?), 0).await
    }
}
