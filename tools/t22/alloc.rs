//! Count allocator calls via uprobes. Prepare all fixtures outside measured windows.
use nos_platform::data::*;
use std::{hint::black_box, num::NonZeroUsize as Size};
#[path = "../t21/key.rs"]
mod key;
use key::*;
#[inline(never)]
fn allocation_window(f: impl FnOnce()) {
    black_box(1);
    f();
    black_box(2);
}
#[inline(never)]
fn positive_control() {
    for _ in 0..100 {
        black_box(vec![7u8; 129]);
    }
}
fn main() {
    let arg = std::env::args().nth(1).unwrap();
    let n: usize = std::env::args().nth(2).unwrap().parse().unwrap();
    let mut t = Tables::new();
    let mut w = t.create::<Nets<32>>().unwrap();
    let a = t.require::<Nets<32>>();
    let r = t.prepare().unwrap().reader(&a).unwrap();
    let (mut gw, g) = share_table(Table::<Nets<32>>::new());
    let mut trie = PatriciaTrie::default();
    for i in 0..n {
        let k = Net::host(i as u128);
        w.upsert(k, 1).unwrap();
        gw.upsert(k, 1).unwrap();
        if arg == "trie" {
            trie.insert(k, 1);
        }
    }
    let mut s = r.subscribe(Size::MIN).unwrap();
    let mut gs = g.subscribe(Size::MIN).unwrap();
    let mut dst = Vec::with_capacity(n);
    let probe = Net::host(0);
    let mut t = Tables::new();
    let a = t.require::<Nets<32>>();
    let _tw = t.create_ordered_prefix::<Nets<32>, _>(trie).unwrap();
    let tr = t.prepare().unwrap().reader(&a).unwrap();
    let mut ts = tr.subscribe(Size::MIN).unwrap();
    let mut small = PatriciaTrie::default();
    for i in 0..=32 {
        small.insert(Net::<32>::new(0, i), 1);
    }
    positive_control();
    allocation_window(|| match arg.as_str() {
        "public" => {
            s.resync(|_, x| {
                black_box(x);
            })
            .unwrap();
        }
        "copy" => {
            s.resync(|_, x| dst.push(*x)).unwrap();
            assert_eq!(dst.len(), n);
        }
        "generic" => {
            gs.resync(|_, x| {
                black_box(x);
            })
            .unwrap();
        }
        "trie" => {
            ts.resync(|_, x| {
                black_box(x);
            })
            .unwrap();
        }
        "ancestors" => {
            assert_eq!(small.ancestors(&probe).count(), 32);
        }
        "reader" => {
            for i in 0..n {
                black_box(r.get_cloned(&Net::host(i as u128)).unwrap());
            }
        }
        _ => panic!(),
    });
}
