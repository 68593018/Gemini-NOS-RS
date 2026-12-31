async fn bench(n: usize) {
    let c = Fixture::open(None);
    let r = Rig::start(&c);
    r.settled(0).await;
    let mut settings = vec![
        Settings {
            mtu: Some(1500),
            admin: Some(Admin::Down),
            addresses: vec![]
        };
        n
    ];
    let mut rx = r.q.subscribe();
    for case in [
        "init", "up", "down", "mtu", "add", "modify", "delete", "noop", "batch10", "batch100",
        "external",
    ] {
        let width = match case {
            "init" => n,
            "batch10" => 10,
            "batch100" => 100,
            _ => 1,
        };
        if width > n {
            continue;
        }
        let mut tx = c.c.begin();
        for (i, s) in settings.iter_mut().enumerate().take(width) {
            match case {
                "up" => s.admin = Some(Admin::Up),
                "down" => s.admin = Some(Admin::Down),
                "mtu" => s.mtu = Some(1499),
                "add" => s.addresses = vec![addr("192.0.2.1")],
                "modify" => s.addresses = vec![addr("198.51.100.1")],
                "delete" => s.addresses.clear(),
                "batch10" => s.mtu = Some(1498),
                "batch100" => s.mtu = Some(1497),
                _ => {}
            }
            tx.edit(&c.t, format!("d{i}"), Some(s.clone())).unwrap();
        }
        let (w, u) = {
            let a = rx.borrow();
            (a.writes, a.updates)
        };
        eprintln!("BEGIN {case}");
        let t = Instant::now();
        if case == "external" {
            ip("link set d0 mtu 1400");
            while r.q.get("d0").unwrap().unwrap().mtu != 1400 {
                rx.changed().await.unwrap();
            }
        } else {
            let v = c.c.commit(&mut tx).unwrap().version;
            rx.wait_for(|a| {
                a.version == Some(v)
                    && a.sync == SyncState::Ready
                    && a.applications.get("d0") == Some(&Application::Applied)
            })
            .await
            .unwrap();
        }
        let ns = t.elapsed().as_nanos();
        let a = rx.borrow();
        println!("{n},{case},{ns},{},{}", a.writes - w, a.updates - u);
        eprintln!("recoveries {}", a.recoveries);
        if case != "external" {
            for (i, s) in settings.iter().enumerate().take(width) {
                let row = r.q.get(&format!("d{i}")).unwrap().unwrap();
                assert_eq!(Some(row.mtu), s.mtu);
                assert_eq!(Some(row.admin), s.admin);
                assert_eq!(
                    row.addresses.iter().copied().collect::<Vec<_>>(),
                    s.addresses
                );
            }
        }
    }
    r.stop().await;
}
