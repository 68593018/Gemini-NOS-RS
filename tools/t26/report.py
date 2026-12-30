"""Render measured values from the three formal rounds for all platforms."""
from pathlib import Path
import csv
import sys

root = Path(sys.argv[1])


def rows(path):
    out = {}
    for row in csv.reader(path.open()):
        index = next(i for i, value in enumerate(row) if value in ("min", "median", "max"))
        out[tuple(row[:index + 1])] = list(map(int, row[index + 1:]))
    return out


def series(data, key, col, div=1):
    values = [data[(*key, label)][col]/div for label in ("median", "min", "max")]
    return f"{values[0]:.6g} [{values[1]:.6g}, {values[2]:.6g}]"


def bench(n, k, limit, subs, cross, op, backend="hash"):
    return ("BENCH", backend, str(n), str(k), str(limit), str(subs), cross, op)


print("""# RS-T26 性能与内存

主机为本地双核 ARM64。另在 GitHub Actions 的原生 ARM64 与 x86_64 上复测。Release、锁定依赖。每个场景第 0 轮预热，随后三轮计入。括号为三轮的最小和最大值，前值为中位数。分位数按轮独立计算。全部场景见 [原始数据](evidence/RS-T26/raw.csv)、[统计](evidence/RS-T26/raw-summary.csv)、[对照](evidence/RS-T26/pair.csv) 与两份架构子目录。

## 关闭历史与 RS-T25 交替对照

scripts/t26.sh pair 将同一调用方分别编入两份 Git 归档，偶数轮先 T25，奇数轮先 T26。下表为百万行 HashMap，每事务纳秒。batch 预建互不重叠的 Candidate，每组只计 Commit，取 64 组均值的上中位数。single 和 cross 沿用 T25 的逐笔计时，后者同时操作 HashMap 及 BTreeMap。包含计时粒度、缓存和主机噪声，不能把小幅差异直接归因于某一条指令。

|主机|场景|T25|T26|中位数变化|
|---|---|---:|---:|---:|""")
for arch in (".","arm64","x86_64"):
    data = rows(root / arch / "pair-summary.csv")
    for op in ["single", "cross"] + [f"batch-1000000-{k}" for k in (1,10,100,1000)]:
        ratio = data["t26",op,"median"][0]/data["t25",op,"median"][0]-1
        print(f"|{arch if arch!='.' else '本地'}|{op}|{series(data,('t25',op),0)}|{series(data,('t26',op),0)}|{ratio:+.1%}|")

raw = rows(root / "raw-summary.csv")
print("""
## Commit 与回滚

下表为本地百万行的 P50 纳秒。关闭和开启使用零订阅，开启组容量 8,192 条。持续淘汰组容量 4 条，单表 1 个订阅，跨表 4 和 16 个订阅。跨表按奇偶分摊总 Key 数，订阅绑定第一张表，单 Key 只测单表。容量与订阅同时变化的组不可用来单独估算淘汰代价。内部测试探针会增加计时开销，与前表公共调用方分开解读。

|后端|Key|关闭|开启|开启后回滚|
|---|---:|---:|---:|---:|""")
for backend in ("hash","tree"):
    for k in (1,10,100,1000):
        cells = [series(raw,bench(1000000,k,limit,0,"false",op,backend),1)
                 for limit,op in ((0,"commit"),(8192,"commit"),(8192,"rollback"))]
        print(f"|{backend}|{k}|"+"|".join(cells)+"|")
print("""
|HashMap 行数|回滚 1 Key P50 ns|回滚 1,000 Key P50 ns|
|---:|---:|---:|""")
for n in [1000,10000,100000,1000000]:
    print(f"|{n}|"+ "|".join(series(raw,bench(n,k,8192,0,"false","rollback"),1) for k in [1,1000])+"|")
print("""
百万行单点测试实际记录 7 次点查、4 次写入和 0 次全表遍历。耗时受缓存和存储索引影响。无逐版本提交。多版本合并、净变化为零和超界拒绝的 P50 纳秒分别为""",
      "、".join(series(raw,bench(2,4,4,0,"true",op,"both"),1) for op in ("merge","noop","gap"))+"。")
print("""
## 显式文件路径

同一次独立进程内保存预填充 HashMap 与空 BTreeMap，再在保留原实例时启动新实例。时间为毫秒。编码计读锁内的完整遍历、JSON 编码及逐行回读，写入和 fsync 用阶段探针近似。总耗时还含 CRC、临时文件、目录同步和探针采样。解析为类型解码、字段检查和增量构造，校验为准备计划、字段复核和跨表规则。恢复总耗时还含读文件、CRC、Apply 与释放临时对象。

|行数|文件 B|编码|写入|文件 fsync|Save|解析|校验|启动|
|---:|---:|---:|---:|---:|---:|---:|---:|---:|""")
for n in [1000,10000,100000,1000000]:
    key = ("DISK",str(n))
    print(f"|{n}|{raw[(*key,'median')][0]}|"+"|".join(series(raw,key,i,1e6) for i in range(1,8))+"|")
d = raw["DISK","1000000","median"]
writer = bench(1000000,1,0,0,"false","save_writer")
print(f"""
百万行进程的保存前、rename 前、恢复后 RSS 中位数为 {d[9]}、{d[12]}、{d[15]} KiB，PSS 为 {d[10]}、{d[13]}、{d[16]} KiB。保存阶段 RSS 差约 {(d[12]-d[9])/1024:.1f} MiB。对应进程高水位为 {d[11]}、{d[14]}、{d[17]} KiB。恢复峰值含原实例、输入、增量表、计划、Undo 和新存储。保存缓冲只在显式路径分配。

第二次 Save 与 Writer 并发，百万行编辑读锁最长等待为 {series(raw,('DISK','1000000'),8,1e6)} ms。编辑加 Commit 的 P99 为 {series(raw,writer,3)} ns，最长为 {series(raw,writer,5,1e6)} ms。阻塞可能落在编辑或提交，极少数长等待在 P99 里并不突出。磁盘操作发生在释放事务锁之后。

## 数据字典

- raw.csv 以重复场景出现的顺序标识第 0 至 3 轮。BENCH 依次为后端、行数、有效 Key 规模、历史记录上限、订阅数、跨表、操作、样本数、P50、P95、P99、P99.9、最大值、按调用时间计算的每秒事务数、平均锁等待、平均持锁、平均历史发布、其中淘汰、Changed Keys 登记。时间单位 ns。历史发布不含 Apply 前草稿构造。save_writer 的锁统计限 Commit，调用延迟含编辑。样本数不足千次时 P99.9 可能等于最大值。
- DISK 依次为行数、字节、编码、写入、文件同步、保存总计、解析、校验、恢复总计、并发编辑最大锁等待，随后是三组 RSS、PSS、VmHWM，时间 ns，内存 KiB。
- pair.csv 为轮次、修订、操作、ns。对应 summary 文件按各列汇总。资源采样的 CPU tick、线程、Task 和 FD 见[稳定性报告](RS-T26-reliability-report.md)。Patricia Trie 只验兼容性。没有设定绝对延迟门槛。""")
