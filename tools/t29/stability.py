from pathlib import Path
from parse import records
from statistics import median
import sys

d = Path(sys.argv[1])
print("""# RS-T29 混合稳定性

每个模式启动三路由器两主机，r1 正常重启 50 次后连续运行至少 600 秒。每轮增加一条静态路由、关闭和恢复链路、删除路由并核对 RIB、FIB、内核及网关。增加时并发四个会话，各读取 8 次独立的直连前缀。周期性双向 Ping。退出时 nos_lab.stop 断言进程返回 0、套接字已清理和 remaining_tasks=0，finish 核对协议 242 路由清理及 Runtime 结束标志。长稳与功能回归可能同时进行，不用于性能比较。

|模式|秒|轮数|查询数|正常重启|存活任务|RSS KiB|PSS KiB|FD|线程|
|---|---|---|---|---|---|---|---|---|---|""")
for mode in ("current", "2"):
    path = d / ("soak-" + mode)
    text = path.read_text()
    rows = records(path)
    assert [r["cycle"] for r in rows if r["case"] == "restart"] == list(range(1, 51))
    assert text.count("r1 stopped SIGTERM") == 51 and "Traceback" not in text
    end = rows[-1]
    assert end["case"] == "finish" and end["seconds"] >= 600 and end["live"] == 0
    cycles = end["cycles"]
    assert f"PASS concurrent {cycles} {cycles * 32}" in text
    samples = [r for r in rows if r["case"] == "sample"]
    assert len(samples) > 15 and samples[-1]["seconds"] > 550

    def span(k):
        vals = [r[k] for r in samples[1:]]
        n = len(vals) // 4
        delta = median(vals[-n:]) - median(vals[:n])
        return f"{min(vals)}–{max(vals)} ({delta:+g})"

    print(
        f"|{mode}|{end['seconds']:.2f}|{cycles}|{cycles * 32}|50|0|"
        + "|".join(map(span, ["Rss", "Pss", "fd", "threads"]))
        + "|"
    )
print("""
资源取去除首个样本后的范围，括号为末四分之一和首四分之一的中位数差。采样无法排除更慢的资源泄漏。current、1、2、4、auto 的独立运行模式回归见 regression/history/runtime-*.log。测试网络全部使用临时 namespace。""")

repeat = d / "repeat-soak"
if repeat.exists():
    import subprocess

    print("""
## 独立复跑

首轮的两组子任务均写出完整结果，外层启动脚本运行中发生编辑，子任务结束后外层解析报错。保留原始证据，并使用固定脚本再次完整执行。以下数据单独列出，不与首轮混合统计。
""")
    report = subprocess.check_output(
        [sys.executable, "-B", __file__, str(repeat)], text=True
    )
    print("\n".join(line for line in report.splitlines() if line.startswith("|")))
