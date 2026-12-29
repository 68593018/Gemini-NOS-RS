use super::cidr;
use nos_model::route::{Entry, Prefix};
pub(super) fn prefix(s: &str) -> Result<Prefix, String> {
    let (ip, n) = cidr(s)?;
    Prefix::new(ip, n).map_err(String::from)
}
pub(super) fn key(p: Prefix) -> String {
    format!("{}/{}", p.network(), p.length())
}
pub(super) fn path(e: &Entry) -> String {
    let h = &e.next_hop;
    format!(
        "{} {:?} via {} dev {} ifindex={}",
        key(e.destination),
        e.source,
        h.gateway
            .map(|g| g.to_string())
            .unwrap_or_else(|| "-".into()),
        h.interface,
        h.index
    )
}
