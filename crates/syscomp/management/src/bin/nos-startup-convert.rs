//! One-shot Format 1 conversion. Never opened by the router.
use nos_contract::{TableSpec, Validate};
use nos_management::Configuration;
use nos_model_interface::{InterfaceConfigTable, Settings};
use nos_model_route::{Routes, StaticRouteConfigTable};
use nos_platform::config::checksum;
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, Visitor},
};
use std::{collections::BTreeMap, fmt, fs, io, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Legacy {
    #[serde(deserialize_with = "unique")]
    interfaces: BTreeMap<String, Settings>,
    routes: Routes,
}
fn unique<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Settings>, D::Error> {
    struct Ports;
    impl<'de> Visitor<'de> for Ports {
        type Value = BTreeMap<String, Settings>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("unique interfaces")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut ports = BTreeMap::new();
            while let Some((k, v)) = map.next_entry()? {
                if ports.insert(k, v).is_some() {
                    return Err(A::Error::custom("duplicate interface"));
                }
            }
            Ok(ports)
        }
    }
    d.deserialize_map(Ports)
}
fn open(p: &Path) -> Result<Configuration, String> {
    fs::metadata(p).map_err(|e| e.to_string())?;
    Configuration::open(p, Default::default())
}
fn convert(src: &Path, dst: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = fs::read(src)?;
    if bytes.len() < 16
        || bytes[..4] != 1u32.to_le_bytes()
        || checksum(&bytes[..bytes.len() - 4]).to_le_bytes() != bytes[bytes.len() - 4..]
    {
        return Err("invalid Format 1 envelope".into());
    }
    let legacy: Legacy = serde_json::from_slice(&bytes[12..bytes.len() - 4])?;
    legacy.routes.validate()?;
    let mut body = 2u32.to_le_bytes().to_vec();
    body.extend_from_slice(&bytes[4..12]);
    fn line(out: &mut Vec<u8>, v: impl serde::Serialize) -> Result<(), serde_json::Error> {
        serde_json::to_writer(&mut *out, &v)?;
        out.push(b'\n');
        Ok(())
    }
    line(
        &mut body,
        (InterfaceConfigTable::NAME, legacy.interfaces.len()),
    )?;
    for (k, v) in &legacy.interfaces {
        InterfaceConfigTable::check(k, Some(v))?;
        line(&mut body, (k, v))?;
    }
    line(
        &mut body,
        (StaticRouteConfigTable::NAME, legacy.routes.0.len()),
    )?;
    for r in &legacy.routes.0 {
        line(&mut body, (r, ()))?;
    }
    body.extend(checksum(&body).to_le_bytes());
    let parent = dst
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = parent.join(format!(".convert-{}", std::process::id()));
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let tmp = dir.join("cold");
        fs::write(&tmp, body)?;
        let c = open(&tmp)?;
        let verified = dir.join("verified");
        c.center.save(&verified).map_err(|e| format!("{e:?}"))?;
        let cold = open(&verified)?;
        if cold.version()? != u64::from_le_bytes(bytes[4..12].try_into()?) {
            return Err("version mismatch".into());
        }
        for (k, v) in &legacy.interfaces {
            if cold.interfaces.with_entry(k, |s| s == Some(v)) != Ok(true) {
                return Err("interface mismatch".into());
            }
        }
        for k in &legacy.routes.0 {
            if cold.routes.with_entry(k, |s| s.is_some()) != Ok(true) {
                return Err("route mismatch".into());
            }
        }
        fs::hard_link(verified, dst)?;
        fs::File::open(parent)?
            .sync_all()
            .map_err(|e| io::Error::other(format!("DirectorySync: {e}")))?;
        println!("verified version={}", cold.version()?);
        Ok(())
    })();
    fs::remove_dir_all(dir)?;
    result
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match &args[..] {
        [cmd, path] if cmd == "check" => {
            println!("{}", open(Path::new(path))?.display()?);
            Ok(())
        }
        [src, dst] => convert(Path::new(src), Path::new(dst)),
        _ => Err("nos-startup-convert SOURCE DESTINATION | check FILE".into()),
    }
}
