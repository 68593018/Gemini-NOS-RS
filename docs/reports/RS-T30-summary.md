# RS-T30 修改前阶段报告

## R1 阶段结论

**NOT READY，等待修改与删除的所有权裁决。** 远端 main 为 7eee16ea89664bde3ec6beea6252bd94f951bf63，rs-t30 修改前归档为 ef296c95cae8872760d925a7d91e82e36ac37d0a，见[起始引用](evidence/RS-T30/r1-start.refs)。保留原基线，未重建。RS-ADJ-33、34 已取代旧的局部确认申请。按 T30-R1.1 第 6 条，本次只提交隔离探针、证据及裁决申请，无 R1 生产实现提交。未合入 main，未启动 RS-T31。

|R1 审核问题|当前答案|
|---|---|
|1～3 查询、扫描和比较基线|生产仍全量读取 RIB、Linux，遍历私有 FIB 副本。尚未直接按 FIB 键比较|
|4 外部保护|相同 metric 的排他新增遭拒，不同 metric 可共存。Replace 和 Delete 均已复现误伤，[实测记录](RS-T30-R1-netlink-operation-report.md)|
|5～7 性能及真实生效|仅有修改前数据，万路由增删改至 FIB 分别 51.930、52.138、52.216 ms，百万修改 619.404 ms。无 R1 数据，不推算收益|
|8 ENOBUFS|基线 20/20，修改后未测，原因未裁定|
|9 新增机制|无生产缓存、线程、进程、公共机制或 Linux 适配改动|
|10～11 端到端及瓶颈|增量链路尚未形成。全量扫描、Dump、重复协调仍在。先裁决安全前提|

[架构决策与申请](RS-T30-R1-architecture-decisions.md) · [V1～V56 映射](RS-T30-verification.md) · [限制](RS-T30-known-limitations.md)。阶段 CI 仅验证对应提交，不能替代增量验收。

## 原始阶段记录（保留历史结论）

**NOT READY，等待局部确认架构裁决。** 本提交只归档 RS-T29 审核、T30.1 基线和[裁决申请](RS-T30-kernel-consistency-report.md)。未交付增量实现，未合入 main，未启动 RS-T31。当前 [验收矩阵](RS-T30-verification.md) 仅反映这一阶段。

原 main 为 aa117b2f0c52b0a2ae89e52ccdba64c823501813。RS-T29 正式结论 CONDITIONAL READY。核对 [52772009534](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52772009534) 后，main 快进到 7eee16ea89664bde3ec6beea6252bd94f951bf63，亦为修改前基线。合入后 CI 为 [52777246609](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52777246609)。验收回执见 [RS-T29 矩阵](RS-T29-verification.md)。

|问题|结论|
|---|---|
|1～3 全量 RIB、内核 Dump、FIB 比较是否消除|均否|
|4 单条工作量|万路由单增诊断窗口读 20004 行 RIB，3 次路由 Dump，FIB 双向比较访问 80013 行，写入和批发布各 1。内核枚举行数未插桩|
|5～6 内部和端到端提升|无 B 版，不能计算。A 版 10K 单增至 FIB 中位数 51.930 ms|
|7 主要成本|全量协调、回读及回声重复处理。未能独立确定最大单项|
|8 确认与保护|生产实现原封保留。局部替代的等价性未证|
|9 增量内存|未引入增量状态，无法评估未来开销|
|10 接口大范围退化|缺修改后对照|
|11 冷启动|20 轮全部发生 Ready 后失步，共 21 次 Forwarding ENOBUFS。未复现 887.739 ms 极值|
|12 端到端增量|尚未形成|
|13 历史限制|全部保留，见[清单](RS-T30-known-limitations.md)|

[审计与复算](RS-T30-baseline-report.md) · [性能](RS-T30-performance-report.md) · [冷启动](RS-T30-stability-report.md) · [兼容性](RS-T30-compatibility-report.md) · [草案](RS-T30-incremental-design.md)
