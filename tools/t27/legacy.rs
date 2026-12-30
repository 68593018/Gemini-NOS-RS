use nos_management::Running;
use nos_model_interface::Settings;
use nos_model_route::{Prefix, StaticRoute};
use nos_platform::config::Config;
use std::{net::Ipv4Addr, time::Instant};
fn main() {
    let path = std::env::temp_dir().join(format!("legacy27-{}", std::process::id()));
    for n in [1000, 10000, 100000, 1000000] {
        let mut model = Running::default();
        for i in 0..n {
            model
                .interfaces
                .0
                .insert(format!("e{i}"), Settings::default());
            model.routes.0.push(StaticRoute {
                destination: Prefix::new(Ipv4Addr::from(0x0a000000u32 + i), 32).unwrap(),
                gateway: Ipv4Addr::new(10, 0, 12, 2),
            });
        }
        let c = Config::new(model).unwrap();
        for round in 0..4 {
            let t = Instant::now();
            let mut tx = c.begin();
            let begin = t.elapsed().as_nanos();
            let t = Instant::now();
            tx.edit().interfaces.0.get_mut("e0").unwrap().mtu = Some(1400 + round);
            let edit = t.elapsed().as_nanos();
            let t = Instant::now();
            c.commit(tx).unwrap();
            let commit = t.elapsed().as_nanos();
            let t = Instant::now();
            c.save(&path).unwrap();
            let save = t.elapsed().as_nanos();
            let t = Instant::now();
            let cold = Config::<Running>::load(&path, None).unwrap();
            let load = t.elapsed().as_nanos();
            assert_eq!(cold.snapshot().value(), c.snapshot().value());
            println!(
                "{n},{round},{begin},{edit},{commit},{save},{load},{}",
                std::fs::metadata(&path).unwrap().len()
            );
        }
    }
    std::fs::remove_file(path).unwrap();
}
