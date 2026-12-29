use super::*;
use rtnetlink::{
    packet_core::*,
    packet_route::{
        RouteNetlinkMessage,
        link::LinkMessage,
        route::{RouteAttribute, RouteMessage, RouteType},
    },
};

#[test]
fn interrupted_or_truncated_dump_returns_no_partial_data() {
    let mut packet = connection::Packet::from(RouteNetlinkMessage::NewLink(LinkMessage::default()));
    packet.finalize();
    let mut bytes = vec![0; packet.buffer_len()];
    packet.serialize(&mut bytes);
    let mut interrupted = bytes.clone();
    packet.header.flags = NLM_F_DUMP_INTR;
    packet.serialize(&mut interrupted);
    bytes.extend(interrupted);
    assert!(matches!(connection::decode(&bytes), Err(Error::Resync(_))));
    bytes.pop();
    assert!(matches!(connection::decode(&bytes), Err(Error::Parse(_))));
}

#[test]
fn unrepresented_paths_cannot_be_written() {
    let mut msg = RouteMessage::default();
    msg.header.kind = RouteType::Unicast;
    msg.attributes.push(RouteAttribute::MultiPath(Vec::new()));
    assert!(!Route::parse(msg).unwrap().supported);
}
#[test]
fn no_runtime_is_an_error() {
    assert!(matches!(Linux::connect(), Err(Error::Connection(_))));
    assert!(matches!(Events::subscribe(), Err(Error::Connection(_))));
}

#[test]
fn prefix_boundaries() {
    let ip = Ipv4Addr::LOCALHOST;
    assert_eq!(Prefix::new(ip, 0).unwrap().network(), Ipv4Addr::UNSPECIFIED);
    assert_eq!(Prefix::new(ip, 32).unwrap().network(), ip);
    assert!(Prefix::new(ip, 33).is_err());
}

#[test]
fn cancelled_dump_requires_new_socket() {
    use std::{
        future::Future,
        task::{Context, Waker},
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mut l = Linux::connect().unwrap();
            let mut request = Box::pin(l.links());
            assert!(
                request
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
            drop(request);
            assert!(matches!(l.links().await, Err(Error::Connection(_))));
            assert!(!Linux::connect().unwrap().links().await.unwrap().is_empty());
        });
}
