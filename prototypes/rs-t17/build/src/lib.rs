//! Only Cargo-selected direct links edges can announce a hook.
//! Manifests resolve the Rust import spelling and local ordering constraints.
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::Path,
};
use toml::Table;

fn manifest(dir: &Path) -> Table {
    let file = dir.join("Cargo.toml");
    println!("cargo::rerun-if-changed={}", file.display());
    fs::read_to_string(&file)
        .unwrap()
        .parse()
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}
fn ident(name: &str) -> &str {
    assert!(
        name != "_"
            && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "invalid Rust identifier: {name}"
    );
    name
}
struct Hook {
    alias: String,
    init: Option<String>,
    start: Option<String>,
    after: BTreeSet<String>,
}
fn selected(product: &Path) -> BTreeMap<String, Hook> {
    let root = manifest(product.parent().unwrap());
    let product = manifest(product);
    let mut aliases = BTreeMap::<String, BTreeSet<String>>::new();
    let targets = product
        .get("target")
        .and_then(|v| v.as_table())
        .into_iter()
        .flat_map(|t| t.values())
        .filter_map(|v| v.as_table());
    for section in std::iter::once(&product).chain(targets) {
        if let Some(deps) = section.get("dependencies").and_then(|v| v.as_table()) {
            for (key, dep) in deps {
                let dep = if dep.get("workspace").and_then(|v| v.as_bool()) == Some(true) {
                    &root["workspace"]["dependencies"][key]
                } else {
                    dep
                };
                let name = dep.get("package").and_then(|v| v.as_str()).unwrap_or(key);
                aliases
                    .entry(name.into())
                    .or_default()
                    .insert(key.replace('-', "_"));
            }
        }
    }
    let mut hooks = BTreeMap::new();
    for (marker, path) in env::vars() {
        if !marker.starts_with("DEP_") || !marker.ends_with("_T17_PATH") {
            continue;
        }
        let pkg = &manifest(Path::new(&path))["package"];
        let name = pkg["name"].as_str().unwrap();
        let links = pkg["links"].as_str().expect("missing links");
        assert_eq!(
            marker,
            format!(
                "DEP_{}_T17_PATH",
                links.to_ascii_uppercase().replace('-', "_")
            ),
            "invalid links marker"
        );
        let names = aliases
            .remove(name)
            .unwrap_or_else(|| panic!("expected direct normal dependency: {name}"));
        assert_eq!(names.len(), 1, "ambiguous aliases for {name}");
        let alias = names.into_iter().next().unwrap();
        ident(&alias);
        let spec = pkg
            .get("metadata")
            .and_then(|m| m.get("t17"))
            .and_then(|v| v.as_table())
            .expect("missing package.metadata.t17");
        assert!(
            spec.keys()
                .all(|k| matches!(k.as_str(), "init" | "start" | "after")),
            "unknown t17 field: {name}"
        );
        let entry = |key: &str| {
            spec.get(key)
                .map(|v| ident(v.as_str().expect("expected entry name")).to_owned())
        };
        let init = entry("init");
        let start = entry("start");
        assert!(init.is_some() || start.is_some(), "no entry: {name}");
        let mut after = BTreeSet::new();
        if let Some(list) = spec.get("after") {
            for item in list.as_array().expect("after must be an array") {
                let peer = item.as_str().expect("expected package name");
                assert!(
                    !peer.is_empty() && after.insert(peer.into()),
                    "invalid after: {name}"
                );
            }
        }
        hooks.insert(
            name.into(),
            Hook {
                alias,
                init,
                start,
                after,
            },
        );
    }
    hooks
}

pub fn generate() {
    let mut hooks = selected(Path::new(&env::var_os("CARGO_MANIFEST_DIR").unwrap()));
    let mut code = String::from(
        "fn main()->lab_platform::Result<()> { lab_platform::run(async {
let mut signals=lab_platform::Signals::install()?;
let mut p=lab_platform::Platform::default();\n",
    );
    let mut jobs = Vec::new();
    while !hooks.is_empty() {
        let name = hooks
            .iter()
            .find(|(_, h)| h.after.iter().all(|p| !hooks.contains_key(p)))
            .unwrap_or_else(|| panic!("lifecycle cycle: {:?}", hooks.keys()))
            .0
            .clone();
        let Hook {
            alias, init, start, ..
        } = hooks.remove(&name).unwrap();
        let i = jobs.len();
        let mut arg = String::new();
        if let Some(init) = init {
            let bind = if start.is_some() {
                arg = format!("state{i},");
                format!("let state{i}=")
            } else {
                String::new()
            };
            writeln!(
                code,
                "eprintln!(\"init {name}\"); {bind}{alias}::{init}(&mut p)?;"
            )
            .unwrap();
        }
        if let Some(start) = start {
            jobs.push((
                name,
                format!("job{i}"),
                format!("{alias}::{start}({arg}&data)?"),
            ));
        }
    }
    code.push_str("let data=p.prepare()?;\n");
    for (_, job, _) in &jobs {
        writeln!(code, "let mut {job}=None;").unwrap();
    }
    code.push_str("let mut outcome:lab_platform::Result<()>=async {\n");
    for (name, job, call) in &jobs {
        writeln!(code, "eprintln!(\"start {name}\"); {job}=Some({call});").unwrap();
    }
    let checks = jobs
        .iter()
        .map(|(_, j, _)| format!("{j}.as_ref().unwrap().1.is_finished()"))
        .collect::<Vec<_>>();
    let failed = if checks.is_empty() {
        "false".to_owned()
    } else {
        checks.join(" || ")
    };
    writeln!(
        code,
        "signals.wait(|| {failed}).await }}.await;\nlet deadline=lab_platform::deadline();"
    )
    .unwrap();
    for (name, job, _) in jobs.iter().rev() {
        writeln!(code,"if let Some(job)={job} {{ outcome=outcome.and(lab_platform::finish(\"{name}\",job,deadline).await); }}").unwrap();
    }
    code.push_str("outcome\n}) }\n");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("assembly.rs"),
        code,
    )
    .unwrap();
}
