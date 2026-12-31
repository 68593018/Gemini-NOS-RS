use super::{Error, Linux, Prefix, Result};
use rtnetlink::{
    AddressMessageBuilder, LinkUnspec,
    packet_core::{NLM_F_CREATE, NLM_F_EXCL},
    packet_route::{
        AddressFamily, RouteNetlinkMessage as Msg,
        address::{AddressAttribute, AddressHeaderFlags, AddressMessage},
        link::{LinkAttribute, LinkFlags, LinkMessage},
    },
};
use std::net::{IpAddr, Ipv4Addr};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub index: u32,
    pub name: String,
    pub admin_up: bool,
    /// Linux IF_OPER_* value (6 means up).
    pub oper_state: Option<u8>,
    pub mtu: u32,
    pub mac: Option<Vec<u8>>,
}
impl Link {
    pub(super) fn parse(m: LinkMessage) -> Result<Self> {
        let (mut name, mut mtu, mut oper_state, mut mac) = (None, None, None, None);
        for a in m.attributes {
            match a {
                LinkAttribute::IfName(v) => name = Some(v),
                LinkAttribute::Mtu(v) => mtu = Some(v),
                LinkAttribute::OperState(v) => oper_state = Some(v.into()),
                LinkAttribute::Address(v) => mac = Some(v),
                _ => {}
            }
        }
        Ok(Self {
            index: m.header.index,
            admin_up: m.header.flags.contains(LinkFlags::Up),
            name: name.ok_or_else(|| Error::Parse("missing name".into()))?,
            mtu: mtu.ok_or_else(|| Error::Parse("missing MTU".into()))?,
            oper_state,
            mac,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Address {
    pub index: u32,
    pub prefix: Prefix,
    pub secondary: bool,
}
impl Address {
    pub(super) fn parse(m: AddressMessage) -> Result<Self> {
        let mut ip = None;
        for a in m.attributes {
            match a {
                AddressAttribute::Local(IpAddr::V4(v)) => {
                    ip = Some(v);
                    break;
                }
                AddressAttribute::Address(IpAddr::V4(v)) => ip = Some(v),
                _ => {}
            }
        }
        Ok(Self {
            index: m.header.index,
            prefix: Prefix::new(
                ip.ok_or_else(|| Error::Parse("missing IPv4".into()))?,
                m.header.prefix_len,
            )?,
            secondary: m.header.flags.contains(AddressHeaderFlags::Secondary),
        })
    }
}

impl Linux {
    pub async fn links(&mut self) -> Result<Vec<Link>> {
        self.dump(Msg::GetLink(LinkMessage::default()))
            .await?
            .into_iter()
            .map(|m| match m {
                Msg::NewLink(l) => Link::parse(l),
                _ => Err(Error::Parse("expected link".into())),
            })
            .collect()
    }
    pub async fn link(&mut self, index: u32) -> Result<Link> {
        self.links()
            .await?
            .into_iter()
            .find(|l| l.index == index)
            .ok_or(Error::NotFound(None))
    }
    pub async fn link_named(&mut self, name: &str) -> Result<Link> {
        self.links()
            .await?
            .into_iter()
            .find(|l| l.name == name)
            .ok_or(Error::NotFound(None))
    }
    pub async fn set_up(&mut self, index: u32, up: bool) -> Result<()> {
        let b = LinkUnspec::new_with_index(index);
        self.change(Msg::SetLink(if up { b.up() } else { b.down() }.build()), 0)
            .await
    }
    pub async fn set_mtu(&mut self, index: u32, mtu: u32) -> Result<()> {
        self.change(
            Msg::SetLink(LinkUnspec::new_with_index(index).mtu(mtu).build()),
            0,
        )
        .await
    }
    pub async fn addresses(&mut self, index: Option<u32>) -> Result<Vec<Address>> {
        let mut result = Vec::new();
        let mut request = AddressMessageBuilder::<Ipv4Addr>::new().build();
        let messages = if let Some(i) = index {
            if i == 0 {
                return Err(Error::NotFound(None));
            }
            request.header.index = i;
            self.filtered_addresses(Msg::GetAddress(request)).await?
        } else {
            self.dump(Msg::GetAddress(request)).await?
        };
        for m in messages {
            let Msg::NewAddress(a) = m else {
                return Err(Error::Parse("expected address".into()));
            };
            if a.header.family == AddressFamily::Inet && index.is_none_or(|i| i == a.header.index) {
                result.push(Address::parse(a)?)
            }
        }
        Ok(result)
    }
    pub async fn add_address(&mut self, index: u32, p: Prefix) -> Result<()> {
        self.change(
            Msg::NewAddress(address(index, p)?),
            NLM_F_CREATE | NLM_F_EXCL,
        )
        .await
    }
    pub async fn delete_address(&mut self, index: u32, p: Prefix) -> Result<()> {
        let msg = address(index, p)?;
        let all = self.addresses(Some(index)).await?;
        let a = all
            .iter()
            .find(|a| a.prefix == p)
            .ok_or(Error::NotFound(None))?;
        // Linux may cascade deletion of secondaries on the same subnet.
        if !a.secondary
            && all.iter().any(|b| {
                b.secondary && b.prefix.length == p.length && b.prefix.network() == p.network()
            })
        {
            return Err(Error::Invalid("remove secondary addresses first"));
        }
        self.change(Msg::DelAddress(msg), 0).await
    }
}
fn address(index: u32, p: Prefix) -> Result<AddressMessage> {
    if index == 0 || p.ip.is_multicast() || p.ip.is_unspecified() {
        return Err(Error::Invalid("invalid interface or unicast address"));
    }
    let mut m = AddressMessageBuilder::<Ipv4Addr>::new()
        .index(index)
        .address(p.ip, p.length)
        .build();
    m.attributes
        .retain(|a| !matches!(a, AddressAttribute::Broadcast(_)));
    Ok(m)
}
