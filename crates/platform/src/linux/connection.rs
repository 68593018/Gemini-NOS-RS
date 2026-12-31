use super::{Error, Result};
use rtnetlink::{
    packet_core::*,
    packet_route::RouteNetlinkMessage as Msg,
    sys::{AsyncSocket, AsyncSocketExt, SocketAddr, TokioSocket, protocols::NETLINK_ROUTE},
};
use std::time::Duration;

pub(super) type Packet = NetlinkMessage<Msg>;

pub(super) fn socket(groups: u32) -> Result<TokioSocket> {
    tokio::runtime::Handle::try_current().map_err(|e| Error::Connection(e.to_string()))?;
    let mut s = TokioSocket::new(NETLINK_ROUTE).map_err(Error::socket)?;
    s.socket_mut()
        .bind(&SocketAddr::new(0, groups))
        .map_err(Error::socket)?;
    Ok(s)
}

pub(super) async fn receive(s: &TokioSocket) -> Result<Vec<Packet>> {
    let (bytes, from) = s.recv_from_full().await.map_err(Error::socket)?;
    datagram(bytes, from)
}

// TokioSocket is nonblocking. Read queued multicast directly after ACK,
// even if the reactor has not yet signalled readability.
pub(super) fn queued(socket: &TokioSocket) -> Result<Option<Vec<Packet>>> {
    match socket.socket_ref().recv_from_full() {
        Ok((bytes, from)) => datagram(bytes, from).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
        Err(e) => Err(Error::socket(e)),
    }
}
fn datagram(bytes: Vec<u8>, from: SocketAddr) -> Result<Vec<Packet>> {
    if from.port_number() != 0 || bytes.is_empty() {
        return Err(Error::Resync("non-kernel or empty datagram".into()));
    }
    decode(&bytes)
}

pub(super) fn decode(mut bytes: &[u8]) -> Result<Vec<Packet>> {
    let mut packets = Vec::new();
    while !bytes.is_empty() {
        let p = Packet::deserialize(bytes).map_err(|e| Error::Parse(e.to_string()))?;
        let len = p.header.length as usize;
        if len < 16 || len > bytes.len() {
            return Err(Error::Parse("invalid nlmsg_len".into()));
        }
        bytes = bytes.get(len.next_multiple_of(4)..).unwrap_or_default();
        if p.header.flags & NLM_F_DUMP_INTR != 0 || matches!(p.payload, NetlinkPayload::Overrun(_))
        {
            return Err(Error::Resync("interrupted dump or overrun".into()));
        }
        packets.push(p);
    }
    Ok(packets)
}

/// One serialized request socket. Cancellation or incomplete replies poison it.
pub struct Linux {
    socket: TokioSocket,
    seq: u32,
    pending: bool,
}
impl Linux {
    pub fn connect() -> Result<Self> {
        Ok(Self {
            socket: socket(0)?,
            seq: 0,
            pending: false,
        })
    }
    pub(super) async fn filtered_addresses(&mut self, msg: Msg) -> Result<Vec<Msg>> {
        // Linux only honours ifa_index on strict RTM_GETADDR dumps.
        self.socket
            .socket_ref()
            .set_netlink_get_strict_chk(true)
            .map_err(Error::socket)?;
        let result = self.dump(msg).await;
        self.socket
            .socket_ref()
            .set_netlink_get_strict_chk(false)
            .map_err(Error::socket)?;
        result
    }
    pub(super) async fn dump(&mut self, msg: Msg) -> Result<Vec<Msg>> {
        self.request(msg, NLM_F_DUMP).await
    }
    pub(super) async fn change(&mut self, msg: Msg, flags: u16) -> Result<()> {
        self.request(msg, flags | NLM_F_ACK).await.map(drop)
    }
    async fn request(&mut self, msg: Msg, flags: u16) -> Result<Vec<Msg>> {
        if self.pending {
            return Err(Error::Connection(
                "incomplete request, reopen socket".into(),
            ));
        }
        self.pending = true;
        self.seq = self.seq.wrapping_add(1);
        let mut packet = Packet::from(msg);
        packet.header.sequence_number = self.seq;
        packet.header.flags = NLM_F_REQUEST | flags;
        packet.finalize();
        let mut buf = vec![0; packet.buffer_len()];
        packet.serialize(&mut buf);
        tokio::time::timeout(
            Duration::from_secs(10),
            self.exchange(&buf, flags == NLM_F_DUMP),
        )
        .await
        .map_err(|_| Error::Resync("request timed out".into()))?
    }
    async fn exchange(&mut self, buf: &[u8], dump: bool) -> Result<Vec<Msg>> {
        if self
            .socket
            .send_to(buf, &SocketAddr::new(0, 0))
            .await
            .map_err(Error::socket)?
            != buf.len()
        {
            return Err(Error::Connection("short send".into()));
        }
        let mut result = Vec::new();
        loop {
            for p in receive(&self.socket).await? {
                if p.header.sequence_number != self.seq {
                    return Err(Error::Resync("sequence mismatch".into()));
                }
                match p.payload {
                    NetlinkPayload::InnerMessage(m) if dump => result.push(m),
                    NetlinkPayload::Done(d) if dump => {
                        self.pending = false;
                        if d.code != 0 {
                            return Err(Error::Resync(format!("dump status {}", d.code)));
                        }
                        return Ok(result);
                    }
                    NetlinkPayload::Error(e) => {
                        self.pending = false;
                        if e.code.is_some() {
                            return Err(Error::errno(-e.raw_code()));
                        }
                        if !dump {
                            return Ok(result);
                        }
                        return Err(Error::Resync("ACK without dump completion".into()));
                    }
                    _ => return Err(Error::Resync("unexpected response".into())),
                }
            }
        }
    }
}
