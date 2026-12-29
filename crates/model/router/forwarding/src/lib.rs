//! Only paths confirmed by kernel observation are published here.
use nos_contract::TableSpec;
use nos_model_route::{Entry, Prefix};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirmed {
    pub path: Entry,
    pub table: u32,
    pub protocol: u8,
    pub metric: u32,
}

pub struct FibTable;
impl TableSpec for FibTable {
    type Key = Prefix;
    type Entry = Confirmed;
    const NAME: &'static str = "IPv4 FIB";
}

#[cfg(test)]
mod tests {
    use super::*;
    use nos_model_route::{NextHop, Source};
    #[test]
    fn confirmed_path_uses_rib_types() {
        let p = Prefix::new("192.0.2.1".parse().unwrap(), 32).unwrap();
        let row: <FibTable as TableSpec>::Entry = Confirmed {
            path: Entry {
                destination: p,
                source: Source::Connected,
                next_hop: NextHop {
                    gateway: None,
                    interface: "lan".into(),
                    index: 7,
                },
            },
            table: 254,
            protocol: 2,
            metric: 0,
        };
        let key: <FibTable as TableSpec>::Key = row.path.destination;
        assert_eq!(key, p);
        assert_eq!(FibTable::NAME, "IPv4 FIB");
    }
}
