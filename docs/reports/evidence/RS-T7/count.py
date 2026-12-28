"""Run at repository root. Inventory of the phase-one source layout."""
import re
import subprocess
from collections import Counter
from pathlib import Path

paths = subprocess.check_output(["git", "ls-files", "crates", "scripts", "tools",
                                 ".github/workflows"], text=True).splitlines()
totals = Counter()
api = Counter()
for p in paths:
    if Path(p).suffix not in (".py", ".rs", ".sh", ".yml"):
        continue
    role = ("integration" if "/tests/" in p else "library" if p.startswith("crates/")
            else p.split("/")[0])
    lines = Counter()
    example = False
    block = None
    for n, raw in enumerate(Path(p).read_text().splitlines(), 1):
        s = raw.strip()
        if not s:
            continue
        if s.startswith(("///", "//!")) and role == "library":
            body = s[3:].strip()
            if body.startswith("```"):
                example = not example
            elif example and body and not body.startswith("//"):
                lines["doctest"] += 1
                continue
        if s.startswith("//" if p.endswith(".rs") else "#") or (p.endswith(".py") and s.startswith('"""')):
            lines["comments"] += 1
            continue
        if role == "library" and s == "#[cfg(test)]":
            role = "unit"
        lines[role] += 1
        if p.endswith(".rs") and re.search(r'\bunsafe\b', s):
            print("UNSAFE", p, n, s)
        if role != "library":
            continue
        if re.search(r'\b(panic!|unwrap\(|expect\(|unreachable!|assert\w*!)', s):
            print("REVIEW", p, n, s)
        if p.endswith("data/mod.rs") and n >= 181:
            continue  # metrics module is not in the default public API
        if raw == "}":
            block = None
        item = re.match(r'pub (?:async )?(struct|enum|trait|const|fn|mod) (\w+)', s)
        kind = None
        if item:
            kind = item[1]
            if kind in ("trait", "enum"):
                block = kind
        elif block == "trait" and re.match(r'^    (type|const|fn) ', raw):
            kind = "trait_member"
        elif block == "enum" and re.match(r'^    [A-Z]', raw):
            kind = "variant"
        if kind:
            module = "data" if "/data/" in p else "config" if "/config/" in p else "root"
            print("API", module, kind, p, n, s)
            api[module,kind] += 1
    print("LOC",p,dict(lines))
    totals.update(lines)
print("TOTAL", dict(totals))
for module in ("root","data","config"):
    print("API_TOTAL",module,{k:v for (m,k),v in api.items() if m==module})
# Verified cfg ranges at 42ded81, including their attributes.
diagnostic = 0
for module, ranges in {
    "mod": [(181,220)],
    "shared": [(90,91),(218,221),(223,228),(230,231),(233,234),(283,284),(286,289)],
    "subscription": [(61,62),(112,114),(117,126),(153,154),(187,188),(214,215),(221,222),(225,226),(230,231)]
}.items():
    source = Path(f"crates/platform/src/data/{module}.rs").read_text().splitlines()
    size = sum(bool(s.strip()) and not s.strip().startswith("//")
               for a,b in ranges for s in source[a-1:b])
    print("DIAGNOSTICS",module,ranges,size)
    diagnostic += size
print("DEFAULT_LIBRARY", totals["library"] - diagnostic)
