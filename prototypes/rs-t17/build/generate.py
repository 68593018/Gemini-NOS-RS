"""Use Cargo-resolved links edges. Read TOML only to name the Rust paths."""
import os
from pathlib import Path
import re
import tomllib


def manifest(root):
    path = root/"Cargo.toml"
    print(f"cargo::rerun-if-changed={path}")
    return tomllib.loads(path.read_text())


def ident(s):
    if not re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*", s):
        raise ValueError(f"invalid Rust identifier: {s}")
    return s


product = Path(os.environ["CARGO_MANIFEST_DIR"])
workspace = product.parent
inherited = manifest(workspace)["workspace"]["dependencies"]
toml = manifest(product)
aliases = {}
for section in [toml, *toml.get("target", {}).values()]:
    for name, dep in section.get("dependencies", {}).items():
        if isinstance(dep, dict) and dep.get("workspace"):
            dep = inherited[name]
        original = dep.get("package", name) if isinstance(dep, dict) else name
        aliases.setdefault(original, set()).add(name.replace("-", "_"))

hooks = {}
for key, root in sorted(os.environ.items()):
    if not (key.startswith("DEP_") and key.endswith("_T17_PATH")):
        continue
    package = manifest(Path(root))["package"]
    name = package["name"]
    if key != 'DEP_'+package["links"].upper().replace("-", "_")+'_T17_PATH':
        raise ValueError("invalid links marker")
    options = aliases.get(name, set())
    if len(options) != 1 or name in hooks:
        raise ValueError(f"ambiguous normal dependency: {name} {options}")
    spec = package["metadata"]["t17"]
    if not (spec.keys() & {"init", "start"}) or spec.keys()-{"init", "start", "after"}:
        raise ValueError(f"invalid entry: {name}")
    hooks[name] = (ident(next(iter(options))), spec)

# after only orders selected peers. Platform.prepare validates required tables.
order = []
pending = set(hooks)
while pending:
    ready = sorted(n for n in pending if not pending.intersection(hooks[n][1].get("after", [])))
    if not ready:
        raise ValueError(f"cycle: {sorted(pending)}")
    order.extend(ready)
    pending.difference_update(ready)

lines = ['fn main()->lab_platform::Result<()> { lab_platform::run(async {',
         'let mut signals=lab_platform::Signals::install()?;',
         'let mut p=lab_platform::Platform::default();']
starts = []
for i, name in enumerate(order):
    alias, spec = hooks[name]
    state = f"state{i}" if "start" in spec else f"_state{i}"
    if "init" in spec:
        prefix = f"let {state}=" if "start" in spec else ""
        lines += [f'eprintln!("init {name}");',
                  f"{prefix}{alias}::{ident(spec['init'])}(&mut p)?;"]
    if "start" in spec:
        arg = state+"," if "init" in spec else ""
        starts.append((name, f"job{i}", f"{alias}::{ident(spec['start'])}({arg}&data)?"))
lines.append("let data=p.prepare()?;")
for _, job, _ in starts:
    lines.append(f"let mut {job}=None;")
lines.append("let mut outcome:lab_platform::Result<()>=async {")
for name, job, call in starts:
    lines += [f'eprintln!("start {name}");', f"{job}=Some({call});"]
exited = " || ".join(f"{j}.as_ref().unwrap().1.is_finished()" for _, j, _ in starts)
lines += [f"signals.wait(|| {exited or 'false'}).await", "}.await;"]
for name, job, _ in reversed(starts):
    lines.append(f'if let Some(job)={job} {{ outcome=outcome.and(lab_platform::finish("{name}",job).await); }}')
lines += ["outcome", "}) }"]
out = Path(os.environ["OUT_DIR"])/"assembly.rs"
out.write_text("\n".join(lines)+"\n")
print(f"cargo::warning=generated {out} from {order}")
