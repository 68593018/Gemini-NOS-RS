"""Count production source lines and root API declarations from committed trees."""
from pathlib import Path
import re
import subprocess as sp

base = "e97b8b8d3b50f893b2dd0ee350bf85244e5e4057"
for revision, side in [(base, "A"), ("HEAD", "B")]:
    def source(path):
        return sp.check_output(["git", "show", revision + ":" + path], text=True)

    print(side, sp.check_output(["git", "rev-parse", revision], text=True).strip())
    lines = 0
    for unit in ["args", "main", "product"]:
        src = source(f"products/router/src/{unit}.rs").split("#[cfg(test)]")[0].rstrip()
        count = len(src.splitlines())
        lines += count
        print(unit, count)
    block = src[src.index("    let (", src.index("    let version = config.version()?;")):
                src.index("    let epoch")]
    print("production", lines, "assembly", len(block.splitlines()))
    print(block)
    total = 0
    for domain in ["network/interface", "router/route", "router/forwarding"]:
        lib = source(f"crates/{domain}/src/lib.rs")
        lib = re.sub(r"pub mod test_support \{.*?\n\}", "", lib, flags=re.S)
        names = re.findall(r"^\s*pub (?:async )?fn (\w+)", lib, re.M)
        total += len(names)
        print(domain, len(names), names)
    print("root functions", total, "bytes", Path(f"target/t34/{side}/nos-router").stat().st_size)
    print("workspace packages", len(re.findall(r'^name = "nos-', source("Cargo.lock"), re.M)))
