# RS-T30 修改前性能

R1 没有 B 版。今后需要分别测量差异计算、ACK、FIB 发布、独立观察到的内核生效及独立核对完成。确认语义变化必须单独解释，不将测试侧 Dump 计入生产路径。安全裁决前不报告优化率。

仅 A 版。ARM64、Release、MultiThread 2 Worker，1K 和 10K 分别预热一轮再测五轮。原始环境、二进制散列和全部样本见 baseline.tar.gz。下列结果不能作为 A/B 降幅。CSV 采用最近秩，五次测量的 P95 和 P99 均落在最大值，不估计低概率尾部。

## 未插桩产品

[stats.csv](evidence/RS-T30/stats.csv) 中 rib、fib、confirmed 为从客户端发起 commit 到相应观察点的纳秒数，含轮询。fib 依据 Forwarding Ready、RIB 版本和持有数量，confirmed 另含 ip 命令枚举并核对，随后检查目标 RIB/FIB。CPU 为进程累计秒，RSS、PSS 单位 KiB，不能直接归因到单次操作。万路由新增样本中位数 RSS 32676、PSS 29345、CPU 1.38 秒。

|10K 操作|至 RIB P50 ms|至 FIB P50 ms|至外部内核核对 P50 ms|
|---|---:|---:|---:|
|新增|8.936|51.930|120.970|
|删除|8.950|52.138|123.302|
|修改|8.554|52.216|113.239|

接口切换使用 lab.change 的直连检查，不能把首次命中状态当成目标静态 RIB 撤销时刻。Down、Up 到 Forwarding Ready 中位数为 21.422、159.573 ms。未测新增退化。

## 插桩产品

[scans.csv](evidence/RS-T30/scans.csv) 的 forward 为日志窗口内协调计时累计纳秒，不是端到端占比。各规模各运行一次，包含事件回声和可能的重试。计数为 resync、路由读取、publish 双向比较的调用次数，fib_compared 为两侧访问行数之和，fib_batch_ops 为提交给 apply_batch 的操作数。fw_writes 是完成协调轮次内的写尝试，未完成轮次可能没有该计数。

10K 单新增，两次 RIB 全扫合计 20004 行，3 次路由 Dump，4 次全表 FIB 比较共 80013 行，写 1、批发布 1。删除和修改另有 writer.remove 直接撤销，不计入 fib_batch_ops。10K 批量 1000 键增删在日志中出现 Route full=1，10、100 键没有超出容量。未证明全部阶段已精确分离。

## 内存实验

[memory.csv](evidence/RS-T30/memory.csv) 覆盖单增删改、无变化、10/100/1000 修改。固定单路径且无外部冲突，预建快照，复用 T29 path、active、foreign 和操作选择逻辑，模拟成功删除后再新增。计时包括原有 owned 遍历副本，不含准备可变输入、RIB 读取、实际内核、FIB 及状态发布。此实验不能充当全算法正确性参考。

|路由数|单修改 P50 ms|
|---|---:|
|1K|0.287|
|10K|4.364|
|100K|57.482|
|1M|619.404|

当前证据显示全量协调和回读是重点成本。没有分离出最大的单一耗时阶段，没有增量内存开销或降幅结论。
