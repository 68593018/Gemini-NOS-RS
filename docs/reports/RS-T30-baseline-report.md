# RS-T30 修改前审计与基线

## R2 当前结论

生产 A 继续使用已校验的 [baseline.tar.gz](evidence/RS-T30/baseline.tar.gz) 和同机正式五轮 CSV。基线提交 ef296c95cae8872760d925a7d91e82e36ac37d0a。原始 NOT READY 与实验保留。未重做基线研究。为补全独立内核通知、批量修改与相同网关对照，额外使用已归档 30f7e7b 构建的 Release 路由器。其 crates、products、Cargo.toml 和 Cargo.lock 与 7eee16ea 完全一致，二进制来源见 R2 原始包 A-origin 和 perf/env。原审计的路径与行号对应历史版本。

## 以下为原阶段记录

R1 直接继承 ef296c9 的基线包、原反例及 CSV，原 SHA256SUMS 全部通过。[R1 操作实验](RS-T30-R1-netlink-operation-report.md)是隔离的正确性测试，不补写或重测性能基线。下文描述原生产代码。

对象为 7eee16ea89664bde3ec6beea6252bd94f951bf63。所有探针均在临时 git archive 副本中运行。未改生产代码。

## 路径审计

1. [Manager::drive](../../crates/router/forwarding/src/lib.rs#L279) 每次进入内循环都执行 sub.resync，包括普通 Changes、状态通知、空闲定时和内核事件。Changes 的键被丢弃。每次将整表克隆插入有序 BTreeMap，没有单独 sort。非 Ready 甚至会在读完后清空。
2. [resync](../../crates/platform/src/data/subscription.rs#L295) 在读锁内遍历并重置订阅游标，返回后才做 Netlink I/O，无跨 await 的 RIB 读锁。有效性检查结合输入换绑、Route 状态、报告版本和表版本。版本变化会重新协调，已经发出的操作不能取消，最终检查和发布之间仍有竞态窗口。
3. [Snapshot::read](../../crates/router/forwarding/src/kernel.rs#L29) 每次读 IPv4 全表再筛 main，并枚举链路。每次写入尝试后再读一轮。普通内核通知含自身回声，3 ms 合并后再次全量处理。空闲 2 秒后同样核对。重复协调可能重试失败项，一致路径通常跳过写入。
4. [reconcile](../../crates/router/forwarding/src/lib.rs#L369) 遍历 owned 校验，复制 published 再逐条确认，先撤无效 FIB。Computing、Starting 暂保有效路径。常规轮次重建 applications，克隆 owned，分别遍历已有路径与完整 RIB。最后重建 Fib 并调用 [publish](../../crates/router/forwarding/src/lib.rs#L200) 双向全表比较，差异非空才 apply_batch。删除 ACK 后另有 writer.remove 直接撤销。FIB 公共表不必每次全写，但比较及私有副本均为全量。
5. 静态路径为 main、协议 242、metric 4242。所有权来自本实例成功操作记录，还需同 metric 唯一、完整属性及设备身份匹配。外部同目的路径阻止静态确认。Connected 要求唯一受支持的 main 路径、协议 2、scope 253、无网关、出口匹配且活动。local 表由 Linux 管理。既有代码不按协议号收编历史路由。
6. 修改先按完整路径删除再排他新增，存在转发间隙。没有事务回滚。拒绝记 rejected、Failed 或 withdrawals。成功 ACK 影响 owned，静态 FIB 正向发布仍需回读并确认。删除 ACK 立即撤销和最终回读应分别验证。通知只触发复核。错误后按事件或空闲定时重试。

## 全量路径

|触发|现行行为|
|---|---|
|冷启、Startup、输入换绑|初始化 FIB 读旧表并清空，绑定后先订阅再取全量，校对最新状态|
|普通变化|同一全量循环，尚无增量分支|
|订阅 ResyncRequired|计 overflows，下一轮 resync。恢复中后续写入通过游标和版本核对继续处理|
|接收失步、ENOBUFS 或读回错误|上抛 Linux 错误时计 losses，清空确认，Lost 后 100 ms 起退避，最高 2 秒，重新打开订阅并全量恢复。写操作错误在协调内单独处理|
|停止、残留|正常退出先失效 FIB，再读回核实本实例 owned，精确删除并复查。遗留未知归属不接管。Drop 非正常退出只失效并报告 Aborted|

## 复算

在仓库根目录运行下列命令。性能数值及限制见[性能报告](RS-T30-performance-report.md)。

```bash
e=docs/reports/evidence/RS-T30
(cd "$e" && sha256sum -c SHA256SUMS)
d=$(mktemp -d)
tar xzf "$e/baseline.tar.gz" -C "$d"
python3 tools/t30/stats.py "$d/pre" | cmp - "$e/stats.csv"
python3 tools/t30/analyze.py "$d" "$d/out"
for f in scans cold memory; do cmp "$d/out/$f.csv" "$e/$f.csv"; done
```

复跑需 Linux、Rust、免交互 sudo 和私有 netns。在同一提交以新目录依次执行 bash tools/t30/baseline.sh "$d/pre"、bash tools/t30/trace.sh "$d/trace"、bash tools/t30/memory.sh >"$d/memory.log" 2>&1。重跑时 d 需另取空目录。前两者复用 tools/t28/lab.py 与 tools/t29/network.py 的五节点拓扑和正常停机校验。
