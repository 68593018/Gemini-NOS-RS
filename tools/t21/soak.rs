use super::*;
use key::*;
pub fn launch<const W: u16>(
    t: &mut Tables,
) -> impl FnOnce(&Prepared, Duration) -> tokio::task::JoinHandle<()> + use<W> {
    let mut w = t
        .create_ordered_prefix::<Nets<W>, _>(PatriciaTrie::default())
        .unwrap();
    let a = t.require_prefix::<Nets<W>>();
    let b = t.require_ordered::<Nets<W>>();
    move |p, duration| {
        let r = p.reader(&a).unwrap();
        let ordered = p.reader(&b).unwrap();
        tokio::spawn(async move {
            let root = Net::new(0, W - 6);
            let mut sub = r.subscribe(Size::MIN).unwrap();
            assert_eq!(sub.resync(|_, _| panic!()), Ok(0));
            let mut epoch = 0;
            let start = Instant::now();
            let mut scans = 0;
            while start.elapsed() < duration {
                epoch += 1;
                let mut ops: Vec<_> = (0..64)
                    .map(|i| Mutation::Upsert(Net::host(i), epoch))
                    .collect();
                let temp = Net::host(128 + (sample(epoch) % 32) as u128);
                ops.extend([
                    Mutation::Upsert(root, epoch),
                    Mutation::Insert(temp, epoch),
                    Mutation::Remove(temp),
                ]);
                w.apply_batch(ops).unwrap();
                let probe = Net::host((sample(epoch) % 64) as u128);
                r.longest_match(&probe, |v| assert_eq!(v, Some((&probe, &epoch))))
                    .unwrap();
                r.parent(&Net::host(4), |v| assert_eq!(v, Some((&root, &epoch))))
                    .unwrap();
                let mut count = 0;
                r.descendants(&root, |_, v| {
                    assert_eq!(*v, epoch);
                    count += 1
                })
                .unwrap();
                assert_eq!(count, 64);
                let page = ordered
                    .page(
                        (Excluded(&root), Included(&root.last())),
                        Some(&Net::host(15)),
                        Size::new(16).unwrap(),
                        |_, v| assert_eq!(*v, epoch),
                    )
                    .unwrap();
                assert_eq!((page.count, page.last_key), (16, Some(Net::host(31))));
                if epoch % 8 == 0 {
                    assert!(matches!(
                        sub.next().await.unwrap(),
                        SubscriptionUpdate::ResyncRequired
                    ));
                    let mut n = 0;
                    assert_eq!(
                        sub.resync(|_, v| {
                            assert_eq!(*v, epoch);
                            n += 1
                        }),
                        Ok(epoch * 67)
                    );
                    assert_eq!(n, 65);
                    scans += 1;
                    sleep(Duration::from_millis(1)).await;
                } else {
                    yield_now().await
                }
            }
            assert_eq!(r.version(), Ok(epoch * 67));
            assert_eq!(r.len(), Ok(65));
            assert_eq!(sub.resync(|_, v| assert_eq!(*v, epoch)), Ok(epoch * 67));
            drop(w);
            assert!(matches!(
                sub.next().await.unwrap(),
                SubscriptionUpdate::Closed
            ));
            println!(
                "PASS width={W} ms={} batches={epoch} mutations={} version={} rows=65 inferred_nodes=127 resync={scans}",
                start.elapsed().as_millis(),
                epoch * 67,
                epoch * 67
            );
        })
    }
}
