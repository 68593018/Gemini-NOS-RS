"""Check the RS-T18 production boundary and report physical source counts."""
from pathlib import Path
import re
import subprocess as sp
import tomllib

base = "5b8bb7f74e5229e4d8202c670c6c89ee869c13f3"


def git(*args):
    return sp.check_output(["git", *args], text=True)


assert not git("diff", base, "--", "Cargo.lock", "**/Cargo.toml", "Cargo.toml")
packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
print("external locked package versions", sum("source" in p for p in packages))
allowed = ["crates/contract/src/lib.rs"] + [
    f"crates/platform/src/data/{name}.rs"
    for name in ("mod", "reader", "storage", "shared", "subscription", "directory")]
for path in git("diff", "--name-only", base, "--", "crates", "products").splitlines():
    assert path in allowed or path.startswith(("crates/platform/examples/t19-",
                                              "crates/platform/tests/")), path
    assert not re.search(r"\bunsafe\b", Path(path).read_text()), path
for path in allowed:
    after = Path(path).read_text()
    before = "" if Path(path).stem in ("directory", "reader") else git("show", base+":"+path)
    if path.endswith("subscription.rs"):
        assert after[:after.index("// Erase the existing")] + after[after.index(
            "#[cfg(test)]\nmod tests"):] == before
    elif path.endswith("shared.rs"):
        assert after.startswith(before+"\n#[cfg(test)]")
    elif path.endswith(("mod.rs", "storage.rs")):
        assert after.startswith(before)
    print(path, len(before.splitlines()), len(after.splitlines()))
for rev in [base, "HEAD"]:
    files = [p for p in git("ls-tree", "-r", "--name-only", rev, "crates", "products").splitlines()
             if "/src/" in p and p.endswith(".rs")]
    lines = "\n".join(git("show", rev+":"+f).rstrip("\n") for f in files)
    print(rev, "src lines including inline tests", len(lines.splitlines()),
          "pub declarations incl reexports", len(re.findall(r"^\s*pub ", lines, re.M)))
print("PASS M1 sources preserved, dependency lock unchanged, no new unsafe")
