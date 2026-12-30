//! Compare each logical event with the full selection and a reconstructed subscriber.
use super::*;
use nos_model_interface::{Address, Admin, Oper, State};
use nos_platform::data::{Table, share_table};
use std::{collections::HashSet, time::Duration};

fn candidate(i: u32, gateway: u8) -> StaticRoute {
    StaticRoute {
        destination: Prefix::new((0xc6336400 + i).into(), 32).unwrap(),
        gateway: [192, 0, 2, gateway].into(),
    }
}

fn port(name: &str, index: u32, last: u8, length: u8) -> State {
    State {
        name: name.into(),
        index,
        admin: Admin::Up,
        oper: Oper::Up,
        mtu: 1500,
        mac: None,
        addresses: [Address {
            ip: [192, 0, 2, last].into(),
            length,
        }]
        .into(),
    }
}

#[tokio::test]
async fn incremental_replay() {
    tokio::time::timeout(Duration::from_secs(30), replay())
        .await
        .unwrap();
}

async fn replay() {
    let mut seed = 0x29a07835_u64;
    println!("SEED {seed}");
    let mut builder = ConfigTables::default();
    let reg = register_config(&mut builder).unwrap();
    let cfg = builder.freeze().unwrap();
    let t = cfg.table(&reg).unwrap();
    let (mut interfaces, table) = share_table(Table::<InterfaceTable>::new());
    let (_tx, status) = watch::channel(InterfaceReport {
        sync: SyncState::Ready,
        ..Default::default()
    });
    let (_bind, inputs) = watch::channel(Input {
        table: table.clone(),
        status,
    });
    let (writer, reader) = create_rib();
    let mut fast = reader.ordered().subscribe(256.try_into().unwrap()).unwrap();
    let mut slow = reader.ordered().subscribe(1.try_into().unwrap()).unwrap();
    fast.resync(|_, _| {}).unwrap();
    slow.resync(|_, _| {}).unwrap();
    let (manager, q) = Manager::new(
        t.subscribe(8.try_into().unwrap()).unwrap(),
        inputs,
        2.try_into().unwrap(),
        writer,
        reader,
    )
    .unwrap();
    let (stop, rx) = oneshot::channel();
    let task = tokio::spawn(manager.run(rx));
    let mut routes = BTreeSet::new();
    let mut rows = BTreeMap::new();
    let mut snapshot = Rib::new();
    let mut v = 0;
    for step in 0..512 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let x = (seed >> 32) as u32;
        let mut edits = Vec::new();
        let mut ports = Vec::new();
        let a = candidate(0, 2);
        let b = candidate(0, 3);
        match step {
            0 => {}
            1 => edits.extend([(a, true), (b, true)]),
            2 => ports.push(("a", Some(port("a", 1, 1, 24)))),
            3 => edits.push((a, false)),
            4 => edits.push((b, true)),
            5 => edits.extend([(b, false), (a, true), (a, false), (a, true)]),
            6 => ports.push(("b", Some(port("b", 2, 4, 24)))),
            7 => ports.push(("b", Some(port("b", 2, 3, 31)))),
            8 => ports.push(("b", None)),
            9 => ports.push(("a", None)),
            10 => ports.push(("a", Some(port("a", 3, 1, 24)))),
            11 => edits.extend((1..21).map(|i| (candidate(i, 2), true))),
            12 => ports.extend([
                ("b", Some(port("b", 4, 5, 30))),
                ("c", Some(port("c", 5, 9, 30))),
                ("d", Some(port("d", 6, 13, 30))),
            ]),
            13 => edits.push((
                StaticRoute {
                    destination: Prefix::new([192, 0, 2, 0].into(), 24).unwrap(),
                    gateway: [192, 0, 2, 2].into(),
                },
                true,
            )),
            14 => ports.push(("a", Some(port("a", 3, 1, 25)))),
            15 => ports.push(("a", Some(port("a", 3, 1, 24)))),
            _ if x % 4 == 0 => {
                let key = ["a", "b", "c", "d"][(x as usize >> 4) % 4];
                let mut state = port(
                    key,
                    key.as_bytes()[0] as u32,
                    ((x >> 8) % 16) as u8,
                    [24, 27, 30, 31, 32][(x as usize >> 12) % 5],
                );
                if x & 4 != 0 {
                    state.admin = Admin::Down;
                }
                if x & 8 != 0 {
                    state.addresses.clear();
                }
                ports.push((key, (x % 20 != 0).then_some(state)));
            }
            _ => {
                for i in 0..1 + x % 6 {
                    let r = candidate(((x >> 7) + i) % 32, 2 + ((x >> 16) % 10) as u8);
                    edits.push((r, !routes.contains(&r)));
                }
            }
        }
        println!("EVENT {step} {edits:?} {ports:?}");
        if !edits.is_empty() {
            let mut tx = cfg.begin();
            for (r, add) in edits {
                tx.edit(&t, r, add.then_some(())).unwrap();
                if add {
                    routes.insert(r);
                } else {
                    routes.remove(&r);
                }
            }
            cfg.commit(&mut tx).unwrap();
        }
        for (name, state) in ports {
            let key = name.to_owned();
            if let Some(row) = state {
                interfaces.upsert(key.clone(), row.clone()).unwrap();
                rows.insert(key, row);
            } else {
                interfaces.remove(&key).unwrap();
                rows.remove(&key);
            }
        }
        tokio::task::yield_now().await;
        loop {
            let r = q.report();
            if r.sync == Sync::Ready
                && r.config_version == Some(cfg.with_running(|v| Ok(v.version())).unwrap())
                && r.interface_version == Some(table.version().unwrap())
            {
                break;
            }
            assert!(!task.is_finished());
            tokio::task::yield_now().await;
        }
        let (expected, decisions) = select::calculate(rows.values().cloned().collect(), &routes);
        assert_eq!(*q.statics(), decisions, "step {step}");
        let delta: HashSet<_> = snapshot
            .keys()
            .chain(expected.keys())
            .filter(|k| snapshot.get(k) != expected.get(k))
            .copied()
            .collect();
        v += delta.len() as u64;
        assert_eq!(q.report().rib_version, v, "step {step}");
        assert_eq!(q.report().changes, v);
        if !delta.is_empty() {
            let SubscriptionUpdate::Changes { keys, version } = fast.next().await.unwrap() else {
                panic!("unexpected overflow")
            };
            assert_eq!(keys, delta);
            assert_eq!(version, v);
            for p in keys {
                if let Some(row) = q.get(p).unwrap() {
                    snapshot.insert(p, row);
                } else {
                    snapshot.remove(&p);
                }
            }
        }
        assert_eq!(snapshot, expected);
        assert_eq!(q.all().unwrap(), expected.into_values().collect::<Vec<_>>());
        if step == 11 {
            assert!(matches!(
                slow.next().await.unwrap(),
                SubscriptionUpdate::ResyncRequired
            ));
            let mut rebuilt = Rib::new();
            assert_eq!(
                slow.resync(|k, e| {
                    rebuilt.insert(*k, e.clone());
                })
                .unwrap(),
                v
            );
            assert_eq!(rebuilt, snapshot);
        }
        println!(
            "PASS {step} version={v} changes={} candidates={} rows={}",
            delta.len(),
            routes.len(),
            snapshot.len()
        );
    }
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert!(q.all().unwrap().is_empty());
}
