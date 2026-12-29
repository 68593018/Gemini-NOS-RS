"""Run from repo root. Compare moved Rust bodies with only documented edits normalized."""
import re
import subprocess as sp
from pathlib import Path

base = "b1b9607533990d139d96be11f864a15f2836ad94"


def old(path):
    return sp.check_output(["git", "show", base+":"+str(path)], text=True)


def normalize(code):
    code = code.replace('#[cfg(feature = "server")]\npub use running::Running;', "")
    code = re.sub(r"(?m)^[ \t]*(?:pub )?use [^;]+;", "", code)
    for item in ('#![cfg(target_os = "linux")]', '#[cfg(test)]\nmod lifecycle;',
                 'pub mod status;', '#[cfg(feature = "server")]\nmod running;'):
        code = code.replace(item, '')
    for marker in ('#[cfg(all(test, feature = "forwarding"))]', '/// Synthetic status source'):
        code = code.split(marker)[0]
    code = code.replace("nos_network::", "nos_").replace("nos_model::", "nos_model_")
    return "\n".join(line for line in code.splitlines() if line.strip())


def check(left, right, path):
    assert left == right, path
    print("PASS", path)


sp.check_call(["git", "diff", "--exit-code", base, "--", "crates/platform", "crates/contract"])
print("PASS platform and contract unchanged")
for d in ("route", "interface", "forwarding"):
    dst = Path("network" if d == "interface" else "router")/d/"src"
    check(normalize(old(f"crates/model/src/{d}.rs")),
          normalize((Path("crates/model")/dst/"lib.rs").read_text()), "model "+d)
    for p in (Path("crates")/dst).glob("*.rs"):
        src = old(f"crates/network/src/{d}/"+("mod.rs" if p.name == "lib.rs" else p.name))
        new = p.read_text()
        if p.name == "lifecycle.rs":
            src, new = [text[text.index("async fn until"):] for text in (src, new)]
        check(normalize(src), normalize(new), p)
check(old("crates/network/src/interface_status.rs"),
      Path("crates/model/network/interface/src/status.rs").read_text(), "interface status")
for p in Path("crates/syscomp/management/src").rglob("*.rs"):
    if p.name == "running.rs":
        src = old("crates/model/src/lib.rs").split("/// One transaction")[1]
        src = src.replace('#[cfg(feature = "running")]\n', '').replace('running-', '')
        src = src.replace('interface::', 'nos_model_interface::').replace('route::', 'nos_model_route::')
        check(src, p.read_text().split("/// One transaction")[1], p)
    else:
        check(normalize(old(str(p).replace("syscomp/", ""))), normalize(p.read_text()), p)
for p in Path("products/router/src").rglob("*.rs"):
    check(normalize(old(p)), normalize(p.read_text()), p)
