"""Recheck acceptance medians from native CSV exports. Run from repository root."""
from pathlib import Path
import csv
from statistics import median
import subprocess
import sys

root = Path(__file__).resolve().parent
old, final = "021389c", "b58468c"


def read(file):
    with file.open() as f:
        return list(csv.DictReader(f))


def core(folder):
    rows = read(folder / "raw.csv")
    summary = read(folder / "median.csv")
    assert len(rows) == 36 and len(summary) == 9
    for item in summary:
        group = [r for r in rows if (r["case"], r["op"]) == (item["case"], item["op"])]
        assert [r["trial"] for r in group] == list("0123")
        for r in group:
            assert (r["profile"], r["batch"], r["subs"], r["n"]) == ("0", "64", "4", "100000")
            if r["op"] == "write":
                assert int(r["records"]) == int(r["notify"]) == 6252
            else:
                assert int(r["keys"]) + int(r["coalesced"]) + int(r["skipped"]) == int(r["consumers"]) * 100000
                assert int(r["overflows"]) == int(r["resyncs"])
                assert (int(r["overflows"]) > 0) == (r["op"] == "slow")
            if r["p50"]:
                ranks = [int(r[k]) for k in ("p50", "p95", "p99", "p999", "max")]
                assert ranks == sorted(ranks)
        for k, v in item.items():
            if k not in ("op", "case") and v:
                assert float(v) == median(float(r[k]) for r in group[1:]), (folder, k)
    print(folder.relative_to(root), len(rows), "rows verified")


def soak(folder):
    rows = [{k:int(v) for k,v in r.items()} for r in read(folder / "series.csv")]
    last = rows[-1]
    assert last["elapsed_ms"] >= 300000 and last["lag"] == 0 and last["drained_batches"] > 0
    for r in rows:
        assert r["churn"] == r["overflows"] == r["recoveries"] == r["commits"] > 0
        assert r["writes"] == r["churn"] * 100097 == r["fast_version"] + r["lag"]
    for a,b in zip(rows, rows[1:]):
        assert all(b[k] > a[k] for k in ("elapsed_ms","writes","reads","fast_version"))
    print(folder.name, last)
    for k in ("rss_kib","lag","max_cycle_us"):
        v = [x[k] for x in rows]
        print(k, min(v), median(v), max(v), "first/last five", median(v[:5]), median(v[-6:-1]))
    rates = [(b["writes"]-a["writes"])/(b["elapsed_ms"]-a["elapsed_ms"])/1000
             for a,b in zip(rows, rows[1:]) if b["elapsed_ms"]-a["elapsed_ms"] >= 9000]
    print("M/s first/last five full intervals", median(rates[:5]), median(rates[-5:]))


if __name__ == "__main__":
    for arch in ("arm64", "x86_64"):
        for checksums in (root / arch).glob("*/*/SHA256SUMS"):
            subprocess.run(["sha256sum", "-c", "SHA256SUMS"], cwd=checksums.parent, check=True)
        base = root / arch
        for rev in (old, final):
            core(base/rev/"core")
        with (base/"pair.csv").open("w") as f:
            subprocess.run([sys.executable, "scripts/subscription-compare.py", base/old/"sub", base/final/"sub"], stdout=f, check=True)
        assert len(list(base.glob("*/*/SHA256SUMS"))) == 4
        pairs = read(base/"pair.csv")
        assert len(pairs) == 30
        hot = [r for r in pairs if r["case"] == "P6" and r["batch"] == "256"]
        assert len(hot) == 2 and all(int(r["after_hash"]) < int(r["before_hash"]) // 2 for r in hot)
        for case in ("P2","P3","P4","P6","P9"):
            group = [r for r in pairs if r["case"] == case]
            ratios = [float(r["speedup"]) for r in group]
            assert len(ratios)==6
            print(arch, case, "min median max", min(ratios), median(ratios), max(ratios))
    for i in (1,2):
        soak(root/f"soak{i}")
    core(root/"local")
