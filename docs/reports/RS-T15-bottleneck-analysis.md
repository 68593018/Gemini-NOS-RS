# RS-T15 瓶颈和架构建议

优先级是本轮建议，未对公共契约或实现做任何优化。收益栏给出实测可影响的时间窗，不能视作获批方案的加速承诺。[分组汇总](evidence/RS-T15/summary.csv)与[实测曲线](RS-T15-performance-report.md)应结合使用。

|编号 / 模块|现象、负载及影响|根因判断与证据|最小后续工作及收益边界|架构影响|优先级 / 阶段|
|---|---|---|---|---|---|
|T15-01 Platform|四读者、百万写吞吐跨轮波动超过历史差异，尾延迟到毫秒级|调度竞争符合观测，锁不是唯一解释，未确认迁移回退。[配对](evidence/RS-T15/PERF-01/core.log.gz) · [负载](../../tools/core/stream.rs)|独占双核再交替复核，先缩小估计误差，不承诺性能收益|仅实验|P1 / M2 风险归档|
|T15-02 Network Interface|批量事件期间发生丢失、状态表暂时无效，影响 RIB 与下一跳|[全量发现和重试](../../crates/network/src/interface/reconcile.rs)遍历 links 和地址，再排空事件。[积压](evidence/RS-T15/PERF-02/backlog.log)|评估合并冗余失效事件，保留丢失后的全量校验。可减少重复扫描，不能消除必要的恢复窗口|优先模块内|P2 / 后续规模扩展|
|T15-03 Network Route|10 万静态、1000 直连改一项仍约 535 ms|[resolve](../../crates/network/src/route/select.rs)逐条遍历 paths，[诊断](evidence/RS-T15/PERF-03/route.log.gz)解析约 494 ms|先评估前缀索引及同一代快照内的下一跳复用，再评估依赖索引。解析是可影响部分，排序与差异成本仍在|索引可先在模块内，增量发布需审核契约|P1 / 后续路由规模扩展|
|T15-04 Network Forwarding|万条表单条安装约 62 ms，空载也每 2 s 读表|[调和循环](../../crates/network/src/forwarding/mod.rs)先读全表、变更后再读。[分段](evidence/RS-T15/PERF-04/trace.log.gz)初查约 11、回读约 14 ms|评估有所有权证据的定点复核及周期审计。影响约 25 ms 的查询窗口，不能跳过确认|涉及 Linux Access 能力，须审核|P1 / 后续规模扩展|
|T15-05 Network Forwarding|万条安装写调用约 191 ms，突发伴随 ENOBUFS 和订阅溢出|[串行请求与 ACK](../../crates/platform/src/linux/connection.rs)，[状态计数](evidence/RS-T15/PERF-07/product.log)和重开退避|先核对事件接收、退避与重试时序，再评估有界请求并发。写调用并非全部可并行，保留逐项错误和最终核验|可能改变请求关联与取消语义|P1 / M2 确认风险，后续设计|
|T15-06 Management|持续查万条表时单线程恢复 277 → 801 ms，四会话吞吐未线性上升|[格式化](../../crates/management/src/cli/forwarding.rs)和[会话执行](../../crates/management/src/session.rs)同步。大表一次非 Query 执行约 9 ms，客户端 CPU 也有影响。[原始](evidence/RS-T15/PERF-08/runtime.log)|先对同步工作时长设观测预算，评估有界隔离，确认取消与版本一致性。可减少单次阻塞，不能承诺消除全部 524 ms 差额|涉及管理面调度和输出边界|P1 / M2 记录限制，后续专项|
|T15-07 Platform Config|万条 Save 约 51 ms，Rollback 约 24 ms|[持久化](../../crates/platform/src/config/persistence.rs)包含往返校验、校验和、文件及目录同步。混合排队归因未完全拆分。[事务](evidence/RS-T15/PERF-06/config.log)|先单独复核文件系统与排队延迟，避免放松持久化保障。文件同步约 8.6 ms 只是其中一段|不改事务契约|P2 / 后续|
|T15-08 Product|双 Worker 无压恢复快约 60 ms，有压反慢约 257 ms，额外约 7.4 MiB PSS|[Runtime 对照](RS-T15-runtime-comparison.md)，[组装点](../../products/router/src/main.rs)。竞争和唤醒增多，不能证明单一因果|保留单线程，避免引入当前额外开销。需专门实验确认多实例压力|默认架构变更需裁决|P1 / M2|
|T15-09 Product|B/C 停机 remaining_tasks 非零，C 预热有首次 Ready 后再失效|[停机取样](../../products/router/src/product.rs)与[预跑](evidence/RS-T15/runtime-pilot.log)。任务释放竞态待证，未观察进程残留|隔离验证 join、阻塞池、回收时序，保留断言。收益为防止误判清理完成|实验方案准入门槛|P1 / M2 禁止切换，后续复核|
|T15-10 Network / Management|真实安装拒绝可见，真实撤回拒绝链路仍无证据|[隔离案例](evidence/RS-T15/PERF-04/failure.log)与[撤回展示](../../crates/management/src/cli/forwarding.rs)。外部替换会破坏等价前提|在可验证所有权下寻找稳定拒绝条件或由架构显式接受缺口。收益为正确性覆盖|不放宽所有权|P1 / M2 裁决|

## 决策边界

1. M2 结束前应明确接受或关闭真实撤回拒绝缺口、历史争议和大表调度限制。若要采用实验 Runtime，须先解释并关闭停机断言失败。当前没有证据支持将实验版本设为默认。没有发现需要紧急改变正式产品语义的 P0 证据。
2. 后续按实际规模先评估 Route 下一跳解析、Forwarding 全量回读与事件压力、CLI 同步工作预算。Interface 应以扫描次数、单次成本和恢复时长共同决定，避免为小表引入不必要状态。资源曲线仅适用于当前盒式设备原型。
3. 分布式 NOS 暂缓。多板卡扩展、Network 业务 Crate 拆分、RS-ADJ-10 声明式 CLI 保留规划。M3 仍负责异常重启、历史资源所有权、产品和 Task 故障恢复。本轮不新增协议、Actor、Scheduler、IPC、HAL、HA、ISSU、VS 或 VRF，不启动 RS-T16。
