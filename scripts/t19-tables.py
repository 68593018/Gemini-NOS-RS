"""Render the measured values without automatic performance verdicts."""
from collections import defaultdict
import json
from math import ceil
from pathlib import Path
import re
from statistics import median
import sys

root = Path(sys.argv[1])


def records(name):
    return [json.loads(line) for line in (root/(name+".jsonl")).read_text().splitlines()]


print("## 读写与通知\n")
print("每格为正式样本耗时中位数，单位 ns。最后两列按各组中位数计算。括号中是六组配对里慢超过 10% 的次数。\n")
print("|负载|A|B|C|D|B 对 A|C 对 B|\n|---|---:|---:|---:|---:|---:|---:|")
for row in records("summary"):
    values = [f"{v['ns_each']:.2f}" for _, v in sorted(row["metrics"].items())]
    changes = [f"{elapsed:+.2f} / {pct:+.1f}% ({k})"
               for elapsed, pct, k in list(row["deltas"].values())[:2]]
    name = " ".join(map(str, row["case"]))
    print("|"+"|".join([name, *values, *(["—"] if len(values) == 3 else []), *changes])+"|")

print("\n## 目录\n")
print("创建和获取按表计，准备按实例计。以下为三轮合并的 P50/P95/P99/P99.9，单位 ns。"
      "PSS 为进程中位数，单位 KiB。单实例准备仅三次，尾分位只表示观测上限。\n")
print("|表/实例数|创建|准备|获取|空/注册/冻结 PSS|\n|---|---|---|---|---|")
groups = defaultdict(list)
for row in records("directory"):
    if row["trial"]:
        groups[row["tables"], row["instances"]].append(row["results"])
for (n, count), results in groups.items():
    assert len(results) == 3
    columns = []
    for metric in ("create_ns", "prepare_ns", "reader_ns"):
        nums = sorted(v for sample in results for v in sample[3][metric])
        assert len(nums) == 3*count*(1 if metric == "prepare_ns" else n)
        columns.append("/".join(str(nums[ceil(len(nums)*p/1000)-1]) for p in (500, 950, 990, 999)))
    mem = "/".join(str(median(s[i]["pss_kib"] for s in results)) for i in range(3))
    print(f"|{n}/{count}|"+"|".join(columns)+f"|{mem}|")

print("\n## 稳定性\n")
print("|模式|实例|毫秒|批次|最终版本|确认次数|扫描次数|两慢订阅恢复次数|\n|---|---|---|---|---|---|---|---|")
notes = []
for mode in ("current", "multi"):
    lines = (root/f"soak-{mode}.log").read_text().splitlines()
    for line in lines:
        if line.startswith("PASS id="):
            fields = re.findall(r"=(\d+|\[.*\])", line)
            print(f"|{mode}|"+"|".join(fields)+"|")
    values = [list(map(int, re.findall(r"=(\d+)", line))) for line in lines if line.startswith("rss=")]
    rss, pss, fd, threads, tasks = zip(*values[1:-1])
    notes.append(f"{mode} 负载期 RSS {min(rss)}～{max(rss)} KiB，PSS {min(pss)}～{max(pss)} KiB，"
                 f"FD {min(fd)}～{max(fd)}，线程 {min(threads)}～{max(threads)}，"
                 f"Task {min(tasks)}～{max(tasks)}，结束时 Task {values[-1][-1]}。")
print("\n"+"\n\n".join(notes))
