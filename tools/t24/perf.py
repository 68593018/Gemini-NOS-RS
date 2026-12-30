"""Summarize measured transaction rounds and the alternating RS-T23 pair."""
import csv
import sys
from pathlib import Path
from collections import defaultdict
from statistics import median

root = Path(sys.argv[1])
series = defaultdict(list)
for _, r,n,k,op,count,*metrics in csv.reader((root/"perf.csv").open()):
    assert len(metrics)==10 and int(count)>=60
    if int(r):
        series[int(n),op,int(k)].append(list(map(float,metrics)))
assert len(series)==112

def span(xs):
    assert len(xs)==3
    return f"{median(xs):.1f} [{min(xs):.1f}, {max(xs):.1f}]"

with (root/"summary.csv").open("w") as file:
    writer=csv.writer(file,lineterminator="\n")
    writer.writerow(["N","op","K","p50","p95","p99","max","ops_s","wait_ns","hold_ns","writes","undone","plan_bytes"])
    for key,values in sorted(series.items()):
        writer.writerow([*key,*map(span,zip(*values))])

print("""# RS-T24 事务性能

[本机环境和基线](evidence/RS-T24/base.txt) · [原始样本统计](evidence/RS-T24/perf.csv) · [全矩阵中位数和波动](evidence/RS-T24/summary.csv)

ARM64 双核、Cargo Release。每张表初始 N 行，三个测试表 A、B、C 使用 HashMap、BTreeMap、HashMap。
固定访问序列 (7919i + 17) mod N + 1，标准库哈希盐由系统生成。
预热轮 0 不计，以下取三轮统计量的中位数。原始列为 TX、轮、N、K、场景、次数、P50、P95、P99、最大、
ops/s、平均等锁 ns、平均持锁 ns、正向写次数、逆向写次数、计划 B。各轮使用 60 至 4000 次操作，四线程组共 8000 次。
单线程吞吐按被测区间总时长折算，parallel 按线程启动至回收的墙钟时间计算。
除 full 外，延迟不计准备 Candidate 的时间。full 包括 Begin、首次编辑和提交；parallel 的吞吐计入准备时间。
计时使用测试构建的线程局部探针，包含计时成本。等待含锁获取，持有统计至释放之前。
计划 B 来自有效项 Vec 容量、每表 Plan、计划指针和逆序日志容量，不含分配器元数据、存储扩容、
Candidate 自身及业务值外部堆。错误路径只计完成构造的结构。零值不代表零分配。

## 百万行表

multi 的 K 是每张表的键数，实际写入 3K，parallel 为四线程每次提交三键。
direct 为测试内部直接读 Data Core，locked 为 ConfigTable，view 为同一读锁下三次查询。
undo 为全部 K 次写完后注入可恢复错误。same、reference、model 分别表示同目标、引用失败和模型复验失败。

|场景|K|P50 ns|P95|P99|最大|ops/s|等待|持有|写|撤销|计划 B|
|---|---|---|---|---|---|---|---|---|---|---|---|""")
for (n,op,k),values in sorted(series.items()):
    if n==1000000:
        print("|"+op+"|"+str(k)+"|"+"|".join(f"{median(x):.0f}" for x in zip(*values))+"|")

print("""
## 单键提交随规模变化

单位为 ns，列出每轮 P50 的中位数 [最低, 最高]。

|每表 N|HashMap|BTreeMap|三表各一键|撤销一键|
|---|---|---|---|---|""")
for n in [1000,10000,100000,1000000]:
    print(f"|{n}|"+"|".join(span([row[0] for row in series[n,op,1]]) for op in ["hash","tree","multi","undo"])+"|")

pairs=defaultdict(list)
for r,label,backend,n,inner,op,k,ns in csv.reader((root/"pair.csv").open()):
    if int(r) and int(inner):
        pairs[backend,int(n),op,int(k),label,int(r)].append(float(ns))
print("""
## RS-T23 同机交替复测

[配对原始数据](evidence/RS-T24/pair.csv) 的前两列为外轮及版本，其余沿用 RS-T23 探针。
先编译两个版本，外轮 0 和各内轮 0 预热。其余交替执行，每个外轮取三个内轮平均耗时的中位数，
再汇总三个外轮。单位 ns。以下为百万行代表结果，使用普通 Release 示例，不带事务计时探针。

|后端|操作|基线|新版本|变化|
|---|---|---|---|---|""")
for backend in ["hash","tree"]:
    for op in ["begin","modify","repeat","hit","fallback"]:
        def samples(label):
            return [median(pairs[backend,1000000,op,int(op!="begin"),label,r]) for r in range(1,4)]
        old,new=samples("old"),samples("new")
        print(f"|{backend}|{op}|{span(old)}|{span(new)}|{100*(median(new)/median(old)-1):+.1f}%|")

def metric(op,k=1,index=0,n=1000000):
    return median([row[index] for row in series[n,op,k]])

def delta(op):
    def average(label):
        return median(median(pairs["hash",1000000,op,1,label,r]) for r in range(1,4))
    return average("new") - average("old")

print(f"""
## 成本分析

百万行 HashMap 的独立单键提交与千行相比变化约 {metric('hash')-metric('hash',n=1000):+.0f} ns。四个规模下，
计数后端的校验和冲突检测始终合计两次点查（含一个关联键），一次正向写，零次遍历。
增加到 1000 键时，实测计划和日志容量从 {metric('undo',1,9):.0f} B 增至 {metric('undo',1000,9):.0f} B，
撤销组分别进行 1 和 1000 次逆向写。容量测量是本次 u64 模型的局部工作空间，
不代表 RSS 或全部堆分配。HashMap 新增触发扩容时仍可能重排存储。

百万行直接 Reader 与双层锁 ConfigTable 的 P50 为 {metric('direct'):.0f} 和 {metric('locked'):.0f} ns。差值包括
时间戳、线程局部统计、键检查、可用性检查、重入保护和异常边界。不能把这 {metric('locked')-metric('direct'):.0f} ns
都归给 RwLock。普通 Release 配对测试中 HashMap 首次编辑变化约 {delta('modify'):+.0f} ns，回退变化约 {delta('fallback'):+.0f} ns；
回退的三轮范围重叠。重复编辑和本地命中不取事务锁，仍多一次可用性检查并使用新的类型擦除槽。
BTreeMap 回退波动范围重叠，不据此推断加锁能加速查询。

四线程争用场景的 P99 达 {metric('parallel',3,2)/1000:.2f} µs，显著高于单线程三键提交。大事务写锁覆盖校验、
计划构造、写入及必要的撤销，最长等待受同实例事务规模和调度影响。
各场景最大值列也是三轮最大值的中位数，各轮极值和波动可查原始 CSV。
""".rstrip())
