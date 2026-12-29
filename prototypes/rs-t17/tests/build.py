"""Exercise Cargo in a disposable sibling workspace, never inside build.rs."""
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import tempfile
import time

ROOT = Path.cwd()
assert ROOT.name == "rs-t17"


def command(*args, ok=True, **extra):
    print("$", *args, flush=True)
    start = time.monotonic()
    proc = sp.run(args, text=True, capture_output=True, timeout=420,
                  env=os.environ | {"CARGO_NET_OFFLINE": "true"} | extra)
    print("elapsed_s", round(time.monotonic()-start, 4), "exit", proc.returncode, flush=True)
    print(proc.stderr, end="")
    if (proc.returncode == 0) != ok:
        raise RuntimeError(proc.stdout[-1500:])
    return proc.stdout if ok else proc.stderr


def build(name, profile, expected, *flags, missing=False, locked=True):
    params = ["-p", "lab-"+name, "--offline", *flags]
    if locked:
        params.append("--locked")
    build_flags = ["--profile", "dev" if profile == "debug" else profile]
    result = command("cargo", "build", *params, *build_flags, "--message-format=json")
    compiled = sorted({r["target"]["name"] for r in map(json.loads, result.splitlines())
                       if r["reason"] == "compiler-artifact" and not r["fresh"]})
    print("compiled", compiled)
    tree = command("cargo", "tree", *params, "--edges", "normal", "--no-dedupe")
    print("\n".join(line for line in tree.splitlines() if "lab-" in line))
    assert "nos-build" not in tree and "toml v" not in tree
    for dep in ("interface", "route", "forwarding", "view"):
        wanted = dep in expected.split() or (missing and dep == "interface")
        assert ("lab-"+dep+" v" in tree) == wanted
        if not wanted:
            assert "lab_"+dep not in compiled
    binary = Path("target", profile, "lab-"+name)
    print("bytes", binary.stat().st_size)
    if missing:
        text = command(str(binary), "current", ok=False)
        assert 'Missing("InterfaceTable")' in json.loads(text.split("Error: ")[-1]) and "start lab-" not in text
        assert "init lab-interface" not in text and "shutdown remaining=0" in text
    else:
        print(command("python3", "-B", "tests/process.py", "check", name, expected, PROFILE=profile))
    if profile == "thin":
        strings = sp.check_output(["strings", binary], text=True)
        assert ("show fib" in strings) == ("forwarding" in expected.split())
    return compiled


with tempfile.TemporaryDirectory(dir=ROOT.parent) as temp:
    copy = Path(temp)
    shutil.copytree(ROOT, copy, dirs_exist_ok=True, ignore=shutil.ignore_patterns("target", "__pycache__", "evidence"))
    os.chdir(copy)
    # Fresh target, then only the tool itself with cached dependencies.
    tool = ["cargo", "build", "-p", "nos-build", "--locked", "--offline"]
    command(*tool)
    command("cargo", "clean", "-p", "nos-build")
    command(*tool)
    command(*tool)
    all_hooks = "interface route forwarding view"
    build("edge", "debug", "interface route")
    build("full", "debug", "interface route view", "--no-default-features")
    build("full", "debug", all_hooks, "--no-default-features", "--features", "dataplane")
    build("full", "debug", all_hooks)
    assert not build("full", "debug", all_hooks)
    # Change the selected direct dependencies in place. View still imports Interface.
    path = Path("full/Cargo.toml")
    src = path.read_text()
    path.write_text(src.replace("lab-interface.workspace = true", ""))
    build("full", "debug", "route forwarding view", missing=True, locked=False)
    path.write_text(src.replace("selection =", "another_name ="))
    build("full", "debug", all_hooks, locked=False)
    path.write_text(src)
    build("full", "debug", all_hooks, locked=False)
    # Active hook metadata changes must invalidate the Product build.
    def generated():
        return {p: p.read_bytes() for p in Path("target/debug/build").glob("lab-full*/**/out/assembly.rs")}

    before = generated()
    assert before
    view = Path("view/Cargo.toml")
    original = view.read_text()
    for change, message in [
        (original.replace('links = "lab_view"', 'links = "lab_route"'), "links"),
        (original.replace('init = "init"', 'init = "bad!"'), "invalid Rust identifier"),
        (original + 'after = ["lab-view"]\n', "lifecycle cycle"),
        (original + 'after = 1\n', "after must be an array"),
        (original.replace('init = "init"', 'init = "absent"'), "cannot find function"),
    ]:
        view.write_text(change)
        err = command("cargo", "build", "-p", "lab-full", ok=False)
        assert message in err, err
    view.write_text(original)
    assert "lab-full" in build("full", "debug", all_hooks, locked=False)
    assert before == generated()
    print("PASS metadata, links, typed hooks, regeneration")
    for profile in ("release", "thin"):
        build("edge", profile, "interface route")
        build("full", profile, all_hooks)
    for assembly in sorted(Path("target").glob("*/build/**/out/assembly.rs")):
        print(assembly, assembly.read_text())
    os.chdir(ROOT)
print("PASS cargo matrix")
