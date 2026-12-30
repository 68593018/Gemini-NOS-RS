"""Validate archived evidence. Pass a final Actions jobs JSON path to verify HEAD too."""
import csv
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess as sp
import sys

out=Path(sys.argv[1])
base="8202a49b12ae9fc04c6b9552810aeb4887659f15"
tested="99ca0aa58401f94e6d082585889c4fa9e769593b"


def git(*args):
    return sp.check_output(["git",*args],text=True)


def ci(path,branch,revision):
    jobs=json.loads(path.read_text())["jobs"]
    assert len(jobs)==2 and {j["name"] for j in jobs}=={"verify (ubuntu-24.04-arm)","verify (ubuntu-24.04)"}
    assert all(j["head_branch"]==branch and j["head_sha"]==revision and
               j["conclusion"]=="success" and j["run_id"]==jobs[0]["run_id"] for j in jobs)
    print("PASS",branch,revision,jobs[0]["run_id"])


for run,branch,revision in [(52646040669,"rs-t21",base),(52648695399,"main",base),(52651402399,"rs-t22",tested)]:
    ci(out/f"{run}.json",branch,revision)
if len(sys.argv)>2:
    ci(Path(sys.argv[2]),"rs-t22",git("rev-parse","HEAD").strip())

sp.run(["git","merge-base","--is-ancestor","9d1ad08f0d5cda10511a7b97a774a2003a70fc22",base],check=True)
assert not git("diff",base,"--","Cargo.toml","Cargo.lock","**/Cargo.toml","products")
assert not git("diff",tested,"--","crates","tools",".github",":(exclude)tools/t22/fixed.rs")
assert set(git("diff","--name-only",base,"--","crates").splitlines())=={
    "crates/platform/examples/t20-soak.rs","crates/platform/src/data/shared.rs"}
shared="crates/platform/src/data/shared.rs"
assert Path(shared).read_text()==git("show",base+":"+shared)+'\n#[cfg(test)]\n#[path = "../../../../tools/t22/faults.rs"]\nmod faults;\n'
for f in Path("tools/t22").glob("*.rs"):
    assert not re.search(r"\bunsafe\b",f.read_text())
assert not re.search(r"^\+.*\bunsafe\b",git("diff",base,"--","crates","tools"),re.M)
assert "nos-model" not in (out/"trees/platform.tree").read_text()
print("PASS architecture, production delta zero")
def tests(s):
    return Counter(re.findall(r"^test (.*) \.\.\. ok$",s,re.M))
before=tests((out/"before.log").read_text())
assert before.total()==130
verify=(out/"verify.log").read_text()
assert "Verification complete" in verify
for flags in ("","--all-features ","--release ","--all-features --release "):
    suffix="cargo test --workspace "+flags+"--locked"
    section,=[x for x in verify.split("\n$ ") if x.splitlines()[0].endswith(suffix)]
    actual=tests(section)
    assert not before-actual and actual.total()>=134
    print("PASS",suffix,actual.total(),"including 130 historical")
assert (out/"selections.log").read_text().count("PASS ")==16
assert len(list((out/"trees").glob("*.tree")))==16
assert (out/"results").read_text().count("PASS ")==21
assert "4 passed; 0 failed" in (out/"faults.log").read_text()
assert "8 passed; 0 failed" in (out/"nodes.log").read_text()
for w in (32,128):
    assert (out/f"width{w}.ops").stat().st_size==100000
assert all("PASS "+name in (out/"compile.log").read_text() for name in
           ("writer-clone","writer-move","escape","frozen","consumed","await","no-clone"))
print("PASS regression, independent builds, compile checks, injected faults, Patricia traces")
for mode in ("current","multi"):
    log=(out/f"soak-{mode}.log").read_text()
    assert len(re.findall(r"^PASS .* ms=18\d{5} ",log,re.M))==4
    assert "tasks=0" in [l for l in log.splitlines() if l.startswith("ms=")][-1]
    assert "runtime dropped" in log and "panicked" not in log
for line in (out/"soak.sha256").read_text().splitlines()[1:]:
    digest,path=line.split()
    if path==shared:
        assert sha256(git("show",base+":"+shared).encode()).hexdigest()==digest
    else:
        assert sha256(Path(path).read_bytes()).hexdigest()==digest
print("PASS both 1800 s runs, source hashes and drain")
assert (out/"wait-alloc.log").read_text().count("windows=2 allocations=0 positive=100")==2
assert (out/"alloc.log").read_text().count("positive=100")==24
for v in ("base","last"):
    rows=list(csv.reader((out/f"cursor-{v}.csv").open()))
    assert len(rows)==12
    for _,count,copies in rows:
        assert int(copies)==(int(count) if v=="base" else min(int(count),1))
cases=Counter()
for phase,j in [("raw",5),("single",4),("pages",4),("load",6),("repeat",6)]:
    for row in csv.reader((out/f"{phase}.csv").open()):
        cases[phase,*row[1:j],row[j+2],row[0]]+=1
        if row[j+2]=="write" and phase in ("load","repeat"):
            assert int(row[j+3])==3000
for i in "0123":
    for n in ("1000","10000","100000","1000000"):
        for b in ("hash","tree","trie"):
            for w in ("32","128"):
                assert cases["raw",w,n,b,"random","build",i]==1
        for op in ("native","public","handle","clone","resync-generic","resync-public"):
            assert cases["single","base","hash16",n,op,i]==1
        for op in ("copy","borrow"):
            assert cases["load","profile","load",n,"sync",op,"wait",i]==1
    for b in ("hash","tree","trie"):
        for n in ("1","4","8","16"):
            assert cases["load","profile","load",n,b,"exact","write",i]==1
        for n,op in [("0","ack"),("4","mixed"),("1","resync")]:
            assert cases["load","profile","load",n,b,op,"write",i]==1
    for size in ("64","128","256","1024"):
        for b,op in [("tree","page"),("trie","page"),("trie","sub")]:
            assert cases["load","profile","load","4",b,op+size,"wait",i]==1
            for v in ("base","last"):
                for pos in ("head","mid","tail","absent","deleted","end"):
                    assert cases["pages",v,"ord" if b=="tree" else "prefix","1000000",f"{op}-{pos}-{size}",i]==1
print("PASS four scales, contention, A/B cursor counts, allocation controls")
if (out/"SHA256SUMS").exists():
    for line in (out/"SHA256SUMS").read_text().splitlines():
        digest,path=line.split(maxsplit=1)
        assert sha256((out/path).read_bytes()).hexdigest()==digest,path
