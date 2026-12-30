//! Disposable probe for the existing Linux methods. Run via netlink-r1.sh only.
use nos_platform::linux::{Error, Linux, Prefix, Route};
use std::env;

fn main() {
    let args: Vec<_> = env::args().collect();
    let ns = std::fs::read_link("/proc/self/ns/net").unwrap();
    assert_ne!(ns.to_str().unwrap(), args[1]);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mut linux = Linux::connect().unwrap();
            let output = match args[4].as_str() {
                "missing" => 999999,
                dev => linux.link_named(dev).await.unwrap().index,
            };
            let route = Route {
                destination: Prefix::new([198, 51, 100, 0].into(), 24).unwrap(),
                gateway: Some(args[3].parse().unwrap()),
                output: Some(output),
                metric: Some(args[5].parse().unwrap()),
                table: args[6].parse().unwrap(),
                protocol: 242,
                scope: 0,
                kind: 1,
                supported: true,
            };
            let result = match args[2].as_str() {
                "add" => linux.add_route(&route).await,
                "replace" | "race" => linux.replace_route(&route).await,
                "delete" => linux.delete_gateway_path(&route).await,
                "checked-delete" => linux.delete_route(&route).await,
                _ => panic!("bad operation"),
            };
            println!("{} {route:?} => {result:?}", args[2]);
            assert!(matches!(
                (args[7].as_str(), result),
                ("ok", Ok(()))
                    | ("exists", Err(Error::Exists(17)))
                    | ("absent", Err(Error::NotFound(Some(3))))
                    | ("missing", Err(Error::NotFound(None)))
                    | ("invalid", Err(Error::Invalid(_)))
                    | (
                        "reject",
                        Err(Error::Kernel(_, _) | Error::NotFound(Some(_)))
                    )
            ));
        });
}
