use nos_platform::data::{Storage, Table, TableSpec, WriteError};
use std::cell::Cell;
use std::net::Ipv4Addr;
use std::rc::Rc;

#[derive(Debug, PartialEq, Eq, Hash)]
struct InterfaceId(u32);

#[derive(Debug, PartialEq, Eq)]
struct InterfaceEntry {
    name: String,
    mtu: u32,
    enabled: bool,
}

fn interface(mtu: u32) -> InterfaceEntry {
    InterfaceEntry {
        name: "eth0".into(),
        mtu,
        enabled: true,
    }
}

struct Interfaces;
impl TableSpec for Interfaces {
    type Key = InterfaceId;
    type Entry = InterfaceEntry;
    const NAME: &'static str = "interfaces";
}

#[derive(PartialEq, Eq, Hash)]
struct RouteKey {
    vrf: u32,
    prefix: Ipv4Addr,
    prefix_len: u8,
}

#[derive(Debug, PartialEq, Eq)]
struct RouteEntry {
    nexthop: Ipv4Addr,
    metric: u32,
}

struct Routes;
impl TableSpec for Routes {
    type Key = RouteKey;
    type Entry = RouteEntry;
    const NAME: &'static str = "routes";
}

#[test]
fn empty_and_missing() {
    let mut table = Table::<Interfaces>::new();
    assert!(table.is_empty());
    assert_eq!(table.len(), 0);
    assert!(!table.contains(&InterfaceId(1)));
    assert_eq!(table.get(&InterfaceId(1)), None);
    assert_eq!(table.remove(&InterfaceId(1)), None);
    assert_eq!(table.iter().count(), 0);
}

#[test]
fn conditional_writes_preserve_original_on_failure() {
    let mut table = Table::<Interfaces>::new();
    table.insert(InterfaceId(1), interface(1500)).unwrap();
    assert!(table.contains(&InterfaceId(1)));
    assert_eq!(
        table.insert(InterfaceId(1), interface(9000)),
        Err(WriteError::AlreadyExists(interface(9000)))
    );
    assert_eq!(
        table.update(InterfaceId(2), interface(500)),
        Err(WriteError::Missing(interface(500)))
    );
    assert_eq!(table.get(&InterfaceId(1)), Some(&interface(1500)));
    assert!(!table.contains(&InterfaceId(2)));
    table.update(InterfaceId(1), interface(1600)).unwrap();
    assert_eq!(table.get(&InterfaceId(1)), Some(&interface(1600)));
    assert_eq!(table.len(), 1);
}

#[test]
fn upsert_and_remove_return_owned_entries() {
    let mut table = Table::<Interfaces>::new();
    assert_eq!(table.upsert(InterfaceId(1), interface(1500)), None);
    assert_eq!(
        table.upsert(InterfaceId(1), interface(9000)),
        Some(interface(1500))
    );
    assert_eq!(table.len(), 1);
    assert_eq!(table.remove(&InterfaceId(1)), Some(interface(9000)));
    assert_eq!(table.remove(&InterfaceId(1)), None);
    assert!(table.is_empty());
}

#[test]
fn iteration_matches_contents_in_any_order() {
    let mut table = Table::<Interfaces>::new();
    for i in [3, 1, 2] {
        table.insert(InterfaceId(i), interface(1500 + i)).unwrap();
    }
    table.remove(&InterfaceId(2));
    let mut pairs: Vec<_> = table.iter().map(|(id, entry)| (id.0, entry.mtu)).collect();
    pairs.sort_unstable();
    assert_eq!(pairs, [(1, 1501), (3, 1503)]);
}

#[test]
fn independent_models_and_instances() {
    let mut ports = Table::<Interfaces>::new();
    let other = Table::<Interfaces>::new();
    let mut routes = Table::<Routes>::new();
    let route = |vrf| RouteKey {
        vrf,
        prefix: Ipv4Addr::new(192, 0, 2, 0),
        prefix_len: 24,
    };
    ports.insert(InterfaceId(1), interface(1500)).unwrap();
    routes
        .insert(
            route(1),
            RouteEntry {
                nexthop: Ipv4Addr::LOCALHOST,
                metric: 10,
            },
        )
        .unwrap();
    assert_eq!(ports.get(&InterfaceId(1)), Some(&interface(1500)));
    assert!(other.is_empty());
    ports.remove(&InterfaceId(1));
    assert_eq!(routes.get(&route(1)).unwrap().metric, 10);
    assert!(!routes.contains(&route(2)));
}

#[test]
fn non_clone_entry_is_borrowed_in_place() {
    let mut table = Table::<Interfaces>::new();
    let entry = interface(1500);
    let buffer = entry.name.as_ptr();
    table.insert(InterfaceId(1), entry).unwrap();
    let borrowed: &InterfaceEntry = table.get(&InterfaceId(1)).unwrap();
    assert_eq!(borrowed.name.as_ptr(), buffer);
    assert!(std::ptr::eq(borrowed, table.iter().next().unwrap().1));
    assert!(std::ptr::eq(borrowed, table.get(&InterfaceId(1)).unwrap()));
}

// Deliberately neither Hash nor Eq. Only the test backend uses PartialEq.
#[derive(PartialEq)]
struct Id(u32);

struct Numbers;
impl TableSpec for Numbers {
    type Key = Id;
    type Entry = u32;
    const NAME: &'static str = "numbers";
}

struct Linear(Vec<(Id, u32)>);
impl Storage for Linear {
    type Key = Id;
    type Entry = u32;

    fn get(&self, key: &Id) -> Option<&u32> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn insert(&mut self, key: Id, value: u32) -> Option<u32> {
        if let Some((_, old)) = self.0.iter_mut().find(|(k, _)| *k == key) {
            return Some(std::mem::replace(old, value));
        }
        self.0.push((key, value));
        None
    }

    fn remove(&mut self, key: &Id) -> Option<u32> {
        let index = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.swap_remove(index).1)
    }

    fn len(&self) -> usize {
        self.0.len()
    }

    fn iter(&self) -> impl Iterator<Item = (&Id, &u32)> {
        self.0.iter().map(|(k, v)| (k, v))
    }
}

#[test]
fn interchangeable_storage_without_hash_or_default() {
    let mut table = Table::<Numbers, _>::with_storage(Linear(vec![(Id(1), 10)]));
    assert_eq!(table.get(&Id(1)), Some(&10));
    assert_eq!(table.insert(Id(1), 5), Err(WriteError::AlreadyExists(5)));
    assert_eq!(table.update(Id(2), 30), Err(WriteError::Missing(30)));
    table.insert(Id(2), 20).unwrap();
    table.update(Id(1), 11).unwrap();
    assert_eq!(table.upsert(Id(1), 12), Some(11));
    assert_eq!(table.iter().map(|(_, v)| v).sum::<u32>(), 32);
    assert_eq!(table.remove(&Id(2)), Some(20));
    assert_eq!(table.len(), 1);
}

#[test]
fn hundred_thousand_entries() {
    const COUNT: u32 = 100_000;
    let mut table = Table::<Interfaces>::new();
    for i in 0..COUNT {
        table.insert(InterfaceId(i), interface(i)).unwrap();
    }
    assert_eq!(table.len(), COUNT as usize);
    assert!(!table.is_empty());
    for i in 0..COUNT {
        assert_eq!(table.get(&InterfaceId(i)), Some(&interface(i)));
        table.update(InterfaceId(i), interface(i + 1)).unwrap();
    }
    assert_eq!(table.len(), COUNT as usize);
    for i in 0..COUNT {
        assert_eq!(table.remove(&InterfaceId(i)), Some(interface(i + 1)));
        assert!(!table.contains(&InterfaceId(i)));
    }
    assert!(table.is_empty());
}

#[test]
fn drop_follows_ownership() {
    struct Tracked(Rc<Cell<u32>>);
    impl Drop for Tracked {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    struct TrackedTable;
    impl TableSpec for TrackedTable {
        type Key = u32;
        type Entry = Tracked;
        const NAME: &'static str = "tracked";
    }

    let drops = Rc::new(Cell::new(0));
    let make = || Tracked(Rc::clone(&drops));
    let mut table = Table::<TrackedTable>::new();
    assert!(table.insert(1, make()).is_ok());
    let rejected = table.insert(1, make());
    assert!(rejected.is_err());
    assert_eq!(drops.get(), 0);
    drop(rejected);
    assert_eq!(drops.get(), 1);
    assert!(table.update(1, make()).is_ok());
    assert_eq!(drops.get(), 2);
    let previous = table.upsert(1, make()).unwrap();
    let removed = table.remove(&1).unwrap();
    assert_eq!(drops.get(), 2);
    assert!(table.insert(2, make()).is_ok());
    drop(table);
    assert_eq!(drops.get(), 3);
    drop(previous);
    drop(removed);
    assert_eq!(drops.get(), 5);
}
