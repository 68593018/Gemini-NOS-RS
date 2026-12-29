# RS-T15 验收矩阵

判定为 **NOT READY**。48 项 PASS，1 项 FAIL，1 项 NOT VERIFIED。PASS 仅说明对应范围内的测量与检查有效。运行中表现、实验停机和真实拒绝分别裁决。正式实现未切换调度器。

[原始证据目录](evidence/RS-T15/)下与下表编号相同的 PERF 子目录存放日志，[汇总 CSV](evidence/RS-T15/summary.csv)保留样本数和分位数。详见[方法与曲线](RS-T15-performance-report.md)、[运行时](RS-T15-runtime-comparison.md)、[稳定性](RS-T15-stability-report.md)及[问题清单](RS-T15-bottleneck-analysis.md)。

|编号|判定|检查范围及依据|
|---|---|---|
|V1|PASS|365667dd0b3f24c35bda4a9198f355e7520f56f2，原生 ARM64 双核，run.log、host.log|
|V2|PASS|沿用 core-bench、data-bench、route-scale、T12 五命名空间、T13 UDS、T14 Lab 和历史功能脚本|
|V3|PASS|quick 复跑、单项重跑、历史比较、原始日志重汇总，失败保留非零退出|
|V4|PASS|PERF-01 三版配对，10 万 48 对、百万 12 对，未证明性能等价|
|V5|PASS|每轮 1563 / 15625 批，保留 P99.9、最大值、调度与锁时长，尾部争议保留|
|V6|PASS|0/1/2/4 读者、正常/慢订阅、随机与热点、Resync|
|V7|PASS|PERF-02 真实 10/100/1000 dummy 发现，诊断分解 links、地址和发布|
|V8|PASS|批量启停、地址增删、单口 MTU 与 Shutdown，复跑要求完整 Ready 表|
|V9|PASS|真实积压触发恢复，校验最终 MTU、RIB、FIB 和 Linux 路由|
|V10|PASS|PERF-03 静态 100 至 100000，模块级|
|V11|PASS|四档直连 1 至 1000 与五档静态交叉|
|V12|PASS|单项修改断言实际 delta 和网关，采集差异与发布|
|V13|PASS|建表、1%、10%、全量及失效恢复，100000 × 1000 完成|
|V14|PASS|PERF-07 正式 100/1000/10000，PERF-04 模块 50000/100000，全部核验|
|V15|PASS|同规模全量撤回及内核剩余集合检查|
|V16|PASS|单条、1%、10%，分别记录 Commit 与确认时间|
|V17|PASS|PERF-04 trace 完整查询、写入与 ACK、回读条数和发布|
|V18|PASS|PERF-07 每档每轮 4.4 s，观测两次周期性回读|
|V19|PASS|PERF-02 backlog 与 PERF-07 大批量真实 ENOBUFS、订阅溢出和恢复|
|V20|PASS|正式逐项比对内核、RIB、FIB，C 预热暂态单列，未豁免最终核对|
|V21|PASS|PERF-02 单接口，PERF-05 按前缀 RIB 和 FIB|
|V22|PASS|三档全表，四档 Running 和 Startup，逐次记录长度|
|V23|PASS|PERF-04 trace 同次请求复制、排序、业务、非 Query、编码、UDS 写和客户端解码，非 Query 含命令处理|
|V24|PASS|PERF-05 会话 1/4/8/16，慢读与断连，PERF-08 压力与提交、保存重叠|
|V25|PASS|有无持续查询六对，同一实例切换接口，实测干扰|
|V26|PASS|正式路由 16384/16385，隔离合成 4 MiB 和接近及超过 8 MiB 帧|
|V27|PASS|PERF-06 Begin、编辑、批改和 Abort，PERF-04 trace 记录复制|
|V28|PASS|双会话冲突、Commit、Running 与分阶段可见时间|
|V29|PASS|Rollback、Save、序列化、写文件和同步|
|V30|PASS|PERF-07 四档读取、完整性、解码、校验|
|V31|PASS|空配置 Router 与独立 nos-cli，任务和线程分列|
|V32|PASS|四档进程内存、空载 CPU、FD、main 路由数量|
|V33|PASS|各预热一次、三次启动，Management 与业务恢复分别确认|
|V34|PASS|A 正式单线程基线及正常停止|
|V35|FAIL|B、C 已测且网络命名空间正确。正式六轮分别 2、3 次停机剩余 Task 非零，多实例复现|
|V36|PASS|PERF-08 六种顺序，混合负载运行至最终一致，停机失败归 V35|
|V37|PASS|A/B/C CPU、PSS、线程、调度等待、切换次数与多实例对照|
|V38|PASS|PERF-09 TOP-1/2/3 TCP 单流、4 流和双向|
|V39|PASS|UDP 100/500 Mbit/s 收端速率和损失|
|V40|PASS|空载、持续 CLI、非路径 MTU 和批量变化，路径中断另测|
|V41|PASS|PERF-10 1/3/6/12 实例，多轮启动和清理，正式 A 通过，实验停机归 V35|
|V42|PASS|PERF-11 原生 ARM64 正式三节点两轮均超过 1800 秒，180 个样本/轮|
|V43|PASS|PERF-11 lifecycle 和 soak，正式启停、冷启动、历史所有权、未知 Socket 和清理|
|V44|NOT VERIFIED|真实安装拒绝和外部冲突已贯通 CLI。真实撤回拒绝仍缺，未注入伪造|
|V45|PASS|逐项比对历史全特性 99 项，另外执行隔离内核生命周期|
|V46|PASS|[ARM64 原生 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52459119402/job/162283450783)，含 Release smoke|
|V47|PASS|[x86_64 原生 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52459119402/job/162283450982)，含 Release smoke|
|V48|PASS|check-workspace、check-linux 及 Git diff，产品、Crate、依赖和默认 Runtime 无改动|
|V49|PASS|T15-01 至 T15-10 问题及建议，未实施优化|
|V50|PASS|六份报告与证据归档至 main。[代码检查](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52467761359)及[交付版本检查](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml?query=branch%3Amain)，交付 SHA 和对应 run 见最终回执|

## RS-T14 计数复核

[命令级 CSV](evidence/RS-T15/regression/t15-counts.csv)由 [perf_counts.py](../../scripts/perf_counts.py) 解析每个 Cargo 命令，将 unit、tests/ 和 Doc-tests 分桶，再与逐测试名行数交叉核对。RS-T14 的 [baseline.log](evidence/RS-T14/baseline.log) 属于 T13 输入；[T14 CI](evidence/RS-T14/ci.log) 的 79 preserved, 99 passed 指保留 79 并实际通过 99。正式产品在 Workspace 中启用业务依赖，默认测试的特性并集随之改变。

|命令口径|单元|集成|文档|通过|忽略|
|---|---:|---:|---:|---:|---:|
|T13 输入默认|11|50|18|79|0|
|T13 输入全特性|31|50|18|99|1|
|T14 基线复跑默认|31|50|18|99|1|
|T14 基线复跑全特性|31|50|18|99|1|
|仅 nos-management server / interface / route / forwarding --lib|2 / 1 / 1 / 2|0|0|各自 2 / 1 / 1 / 2|0|
|仅 nos-platform linux-access|16|48|18|82|0|
|Workspace --doc|0|0|18|18|0|

Debug 与 Release 的 Workspace 行一致。每行独立，不能把默认、全特性、重复构建、Feature 或文档再相加。忽略项 kernel_lifecycle 通过 forwarding-test.sh 在独立网络命名空间另跑。Linux、Interface、Route、Forwarding、Management、Router 六个脚本组也不加入 99。见[回归明细](evidence/RS-T15/regression/)。
