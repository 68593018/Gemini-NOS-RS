use nos_model_forwarding::Confirmed;
use nos_model_route::{Entry, NextHop, Prefix, Source};
use nos_platform::data::{Mutation, SubscriptionUpdate};
use std::{num::NonZeroUsize, ops::Bound::Unbounded};

fn prefix(i: u32, len: u8) -> Prefix {
    Prefix::new(i.into(), len).unwrap()
}
fn rib(p: Prefix, index: u32) -> Entry {
    Entry {
        destination: p,
        source: Source::Static,
        next_hop: NextHop {
            gateway: Some([10, 0, 0, 1].into()),
            interface: "lan".into(),
            index,
        },
    }
}
fn fib(p: Prefix, index: u32) -> Confirmed {
    Confirmed {
        path: rib(p, index),
        table: 254,
        protocol: 242,
        metric: 4242,
    }
}

macro_rules! cases {
    ($test:ident,$new:path,$make:ident) => {
        #[tokio::test]
        async fn $test() {
            let (mut w, r) = $new();
            for size in [0, 1025, usize::MAX] {
                assert!(r.page(None, size).is_err())
            }
            let keys = [
                prefix(0, 0),
                prefix(0, 1),
                prefix(0, 32),
                prefix(0x0a000000, 8),
                prefix(0x0a000000, 24),
                prefix(0x80000000, 1),
                prefix(u32::MAX, 32),
            ];
            for n in 0..=keys.len() {
                if n > 0 {
                    let k = keys[n - 1];
                    w.upsert(k, $make(k, 1)).unwrap();
                }
                let mut expected = Vec::new();
                r.ordered()
                    .range((Unbounded, Unbounded), NonZeroUsize::MAX, |_, v| {
                        expected.push(v.clone())
                    })
                    .unwrap();
                for size in [1, 2, 3, 4, 6, 7, 8, 1024] {
                    let mut after = None;
                    let mut got = Vec::new();
                    loop {
                        let (rows, next) = r.page(after, size).unwrap();
                        assert_eq!(rows.len(), size.min(n - got.len()));
                        got.extend(rows);
                        if got.len() == n {
                            assert!(next.is_none());
                            break;
                        }
                        assert_eq!(next, Some(keys[got.len() - 1]));
                        assert!(next > after);
                        after = next;
                    }
                    assert_eq!(got, expected);
                }
            }
            let mut sub = r.ordered().subscribe(NonZeroUsize::MIN).unwrap();
            sub.resync(|_, _| {}).unwrap();
            let (_, last) = r.page(None, 4).unwrap();
            assert_eq!(last, Some(keys[3]));
            let before = prefix(1, 32);
            let later = prefix(0x0b000000, 8);
            w.apply_batch(vec![
                Mutation::Remove(last.unwrap()),
                Mutation::Upsert(before, $make(before, 1)),
                Mutation::Upsert(later, $make(later, 1)),
                Mutation::Remove(keys[5]),
                Mutation::Update(keys[4], $make(keys[4], 2)),
            ])
            .unwrap();
            assert_eq!(
                r.page(last, 3).unwrap(),
                (
                    vec![$make(keys[4], 2), $make(later, 1), $make(keys[6], 1)],
                    None
                )
            );
            assert!(matches!(
                sub.next().await.unwrap(),
                SubscriptionUpdate::ResyncRequired
            ));
            let mut recovered = Vec::new();
            sub.resync(|p, _| recovered.push(*p)).unwrap();
            recovered.sort();
            assert_eq!(
                recovered,
                [keys[0], keys[1], keys[2], before, keys[4], later, keys[6]]
            );
            assert_eq!(r.page(last, 1).unwrap().1, Some(keys[4]));
            assert_eq!(r.page(Some(keys[6]), 2).unwrap(), (vec![], None));
        }
    };
}
cases!(rib_pages, nos_route::create_rib, rib);
cases!(fib_pages, nos_forwarding::create_fib, fib);
