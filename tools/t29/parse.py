"""Parse scale samples. Wall times ns, memory KiB and process CPU ticks."""

import re, json


def memory(file):
    values = {}
    rows = {}
    raw = file.read_text()
    assert "PASS scale" in raw, file
    previous = 0
    for line in raw.splitlines():
        if line.startswith("ORIGIN "):
            origin = int(line.split()[1])
        if line.startswith("SENSE ") and rows:
            values["sense"] = int(line.split()[1]) - origin - values.get("commit", 0)
        if line.startswith("T28 "):
            _, name, val = line.split()
            values[name] = int(val)
        if " ns=" in line:
            label = line.split()[0]
            values.update({k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", line)})
            assert values["published"] == values["changes"], (label, values)
            values["internal"] = values["calculate"] + values["compare"]
            rows[label] = values
            values = {}
        if line.startswith("Pss:"):
            pss = int(line.split()[1])
        if line.startswith("user_ticks="):
            u, s, rss = map(
                int,
                re.search(
                    r"user_ticks=(\d+) system_ticks=(\d+).*VmRSS:\s+(\d+)", line
                ).groups(),
            )
            if rows and "rss" not in rows[label]:
                rows[label].update(rss=rss, pss=pss, cpu_ticks=u + s - previous)
            previous = u + s
    assert (
        list(rows)
        == "build delete add modify batch10 batch100 batch1000 mixed resync down up lost reachable".split()
    )
    return rows


def records(file):
    return [
        r
        for line in file.read_text().splitlines()
        if line.startswith("DATA ")
        for r in [json.loads(line[5:])]
        if "case" in r
    ]
