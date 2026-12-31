use super::{Address, Error, Link, Result, Route, connection};
use rtnetlink::{
    MulticastGroup as Group,
    packet_core::NetlinkPayload,
    packet_route::{AddressFamily::Inet, RouteNetlinkMessage as Msg},
    sys::{AsyncSocket, TokioSocket},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    LinkUpsert(Link),
    LinkDeleted(Link),
    AddressAdded(Address),
    AddressDeleted(Address),
    RouteUpsert(Route),
    RouteDeleted(Route),
}
/// Pull-based multicast. At most one decoded datagram is buffered.
/// After any error discard the subscription, subscribe again and re-query.
pub struct Events {
    socket: TokioSocket,
    remaining: std::vec::IntoIter<connection::Packet>,
}
impl Events {
    pub fn subscribe() -> Result<Self> {
        let groups = [Group::Link, Group::Ipv4Ifaddr, Group::Ipv4Route]
            .into_iter()
            .fold(0, |bits, g| bits | 1 << (g as u32 - 1));
        Ok(Self {
            socket: connection::socket(groups)?,
            remaining: Vec::new().into_iter(),
        })
    }
    /// Interface has its own socket and does not consume route notifications.
    pub fn interfaces_only(&mut self) -> Result<()> {
        self.socket
            .socket_ref()
            .drop_membership(Group::Ipv4Route as u32)
            .map_err(Error::socket)
    }
    pub fn try_recv(&mut self) -> Result<Option<Event>> {
        loop {
            if let Some(e) = self.buffered()? {
                return Ok(Some(e));
            }
            let Some(batch) = connection::queued(&self.socket)? else {
                return Ok(None);
            };
            self.remaining = batch.into_iter();
        }
    }
    pub async fn recv(&mut self) -> Result<Event> {
        loop {
            if let Some(e) = self.buffered()? {
                return Ok(e);
            }
            self.remaining = connection::receive(&self.socket)
                .await
                .map_err(|e| match e {
                    Error::Resync(_) => e,
                    _ => Error::Resync(e.to_string()),
                })?
                .into_iter();
        }
    }
    fn buffered(&mut self) -> Result<Option<Event>> {
        for p in self.remaining.by_ref() {
            let NetlinkPayload::InnerMessage(m) = p.payload else {
                return Err(Error::Resync("unexpected multicast payload".into()));
            };
            let event = match m {
                Msg::NewLink(l) => Link::parse(l).map(Event::LinkUpsert),
                Msg::DelLink(l) => Link::parse(l).map(Event::LinkDeleted),
                Msg::NewAddress(a) if a.header.family == Inet => {
                    Address::parse(a).map(Event::AddressAdded)
                }
                Msg::DelAddress(a) if a.header.family == Inet => {
                    Address::parse(a).map(Event::AddressDeleted)
                }
                Msg::NewRoute(r) if r.header.address_family == Inet => {
                    Route::parse(r).map(Event::RouteUpsert)
                }
                Msg::DelRoute(r) if r.header.address_family == Inet => {
                    Route::parse(r).map(Event::RouteDeleted)
                }
                _ => continue,
            };
            return event.map(Some).map_err(|e| Error::Resync(e.to_string()));
        }
        Ok(None)
    }
}
