"""Run at repo root, passing an RS-T16 worktree as the first argument."""
import json
from pathlib import Path
import re
import sys
import tomllib

evidence = Path(__file__).parent


def production(path, src):
    if path.name in ("lifecycle.rs", "tests.rs"):
        return ""
    text = re.sub(r"(?ms)^#\[cfg\(test\)\]\nmod \w+ \{.*?^\}\n", "", src)
    text = re.sub(r"(?m)^#\[cfg\(test\)\]\nmod \w+;\n", "", text)
    text = re.split(r'(?m)^#\[cfg\((?:all\(\s*test,|feature = "test-support")', text)[0]
    return re.sub(r"(?s)/// Test fixture.*?\n}\n", "", text)


def measure(root, side):
    meta = json.loads((evidence/side/"meta.json").read_text())
    third = [p for p in tomllib.loads((root/"Cargo.lock").read_text())["package"] if "source" in p]
    print(side, len(meta["workspace_members"]), len(third))
    total = [0, 0, 0]
    for package in sorted(meta["packages"], key=lambda p: p["name"]):
        if package["source"]:
            continue
        folder = root/Path(package["manifest_path"]).parent.relative_to(meta["workspace_root"])
        assert tomllib.loads((folder/"Cargo.toml").read_text())["lints"]["workspace"]
        values = [0, 0, 0]
        for f in (folder/"src").rglob("*.rs"):
            src = f.read_text()
            prod = production(f, src)
            values[0] += len(src.splitlines())
            values[1] += len(prod.splitlines())
            values[2] += len(re.findall(
                r"(?m)^\s*pub (?:async |const fn )?(?:struct|enum|trait|type|fn|const|mod|use|static)\b", prod))
        total = [a+b for a, b in zip(total, values)]
        print(package["name"], *values, package["features"], folder.relative_to(root))
    print("total", *total)
    for d in ("crates", "products", "tools"):
        for f in (root/d).rglob("*.rs"):
            assert not re.search(r"\bunsafe\b", f.read_text()), f
    return third


assert measure(Path(sys.argv[1]), "before") == measure(Path.cwd(), "after")
print("PASS external lock entries identical, no unsafe tokens")
