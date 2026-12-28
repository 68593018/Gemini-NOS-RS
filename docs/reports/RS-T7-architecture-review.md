# RS-T7 第一阶段架构审核

**未发现阻断第一阶段关闭的架构问题。** 审核范围为 [M0/M1](../development/roadmap.md) 的工程与 Platform 数据核心。以下按[原决策](../architecture/architecture-decisions.md)核对实现。当前行为与使用方法见[软件架构](../architecture/software-architecture.md)，逐项测试见[验证矩阵](RS-T7-verification.md)。

## 设计与实现核对

|依据|核对的实现|结论与约束|
|---|---|---|
|AD-01、02、14、19|[包配置](../../crates/platform/Cargo.toml)与[库入口](../../crates/platform/src/lib.rs)|Workspace 统一元数据、依赖锁与 lint。无网络模型反向依赖。Tokio sync 提供 Notify 和 watch，库不创建运行时或调度器|
|AD-05、15，[T1](../architecture/data/RS-T1-design.md)|[Table](../../crates/platform/src/data/mod.rs)、[Storage](../../crates/platform/src/data/storage.rs)|规格身份和后端关联类型在编译时约束。HashMap 是默认实现，Linear 测试说明可以替换。后端必须接受合法写入并维持精确键语义|
|AD-15，[T2](../architecture/data/RS-T2-design.md)|[共享表](../../crates/platform/src/data/shared.rs)|表由 Arc 共同维持，唯一写者可转移，读者不可提升权限。回调借用不逃逸，未要求整表或值复制。Entry 内部可变性仍由模型自律|
|AD-07、17，[T3](../architecture/data/RS-T3-design.md)|[订阅](../../crates/platform/src/data/subscription.rs)|注册与全量确认分别受表读锁保护。首次或失步时按同版本全量替换，随后独立收集合。回绕使旧窗口失效。Weak 注册及 Drop 回收，无每个消费者专属运行时任务|
|[T4](../architecture/data/RS-T4-design.md)、[T6.2](RS-T6.2-design.md)|WriteHandle::commit、apply_batch、Batch::publish、Slot::record|单表写锁隔离整批，结果逐项保留。T3 的单写 modify 与 T4 的批写共用 commit。A 的缺席推断只从较早有效窗口传给较晚窗口，满槽仍查重。B 仅在多个槽、未回绕、至少 64 次成功变更且验证完整周期不超过 32 时折叠发布键。无操作重排|
|AD-16，[T5](../architecture/config/RS-T5-design.md)|[事务与通知](../../crates/platform/src/config/mod.rs)、[文件实现](../../crates/platform/src/config/persistence.rs)|Candidate 独立编辑，Drop 取消，Running 唯一，冲突与中心身份分开判断。回退发布新版本，配置版本耗尽拒绝提交。Startup 显式保存和恢复，配置订阅可合并版本|
|AD-06、16、17|[配置驱动状态测试](../../crates/platform/tests/config_dataflow.rs)|观察到配置先成功、业务稍后计算、状态再发布。两个版本域独立，测试内由业务显式传递因果关系，未接入实际设备|

## 一致性与失效边界

- 表锁先于注册表或槽锁。持有注册表锁时只收集槽引用，登记逐槽完成。Batch 比表守卫先声明，正常或展开时守卫先释放，再通知。消费者取走集合后独立处理，不会阻止其他槽推进。慢槽溢出不影响其他确认点，但其全量扫描仍会延迟同表写者。
- 订阅确认发生在取走集合或完成全量时。取消未完成的等待安全，取回之后若消费失败，调用方须从权威表重新同步。重读可能得到后续版本，状态表不能提供逐事件历史。Writer 关闭、写锁中毒与配置中心关闭分别走 Closed、Poisoned 和 None。
- 校验在发布临界区外执行，提交时比较基线对象身份。旧配置快照和事务可能延长旧值寿命。持久化串行选择快照，文件替换失败与目录同步失败有不同可见性。单中心约束不能协调多个进程。配置快照不改变公共状态表的读锁扫描机制。

## RS-T6 归档裁决

保留 **RS-T6.3 CONDITIONAL READY**。本轮只在临时归档副本中运行[复核脚本](evidence/RS-T7/recheck.sh)，未执行性能负载或改写历史记录。[复核日志](evidence/RS-T7/performance-check.log)包括 T6.1 的 1,240 行、310 个中位数、57 份延迟频数和 P8，T6.2 的五张对照表逐字节一致，T6.3 的 24 份 CSV 校验和与两张配对表复核通过。

|阶段|归档结果与解释|
|---|---|
|[T6.1 原始基线](RS-T6.1-performance.md)与[瓶颈](RS-T6.1-bottleneck-analysis.md)|双核 ARM64，core-bench 普通组开启 bench-metrics，四快、10 万项、批长 64 写 1.320 M项/s，快槽合计 4.567 M键/s。持续成本来自各槽登记、散列和扩容，全量扫描竞争主导部分最坏延迟。bench-profile 仅用于归因|
|[T6.2 A、B](RS-T6.2-performance.md)|同一 ARM64 驱动的无插桩 Release 对照中，A 对不同键 1/4/16 槽的吞吐比中位数为 1.057/1.066/1.064。B 对 A 的 16 槽、16 热点键、批长 256 约 6.15 倍。单条写不具备该批内收益|
|[T6.2 C](RS-T6.2-summary.md)|百万行四槽批长 64，相同业务量下最大写延迟 62.68 → 30.51 ms，但 P99.9 从 6.02 增至 7.31 ms，额外峰值 15,620 KiB。仅保留工具原型，未引入独立状态快照|
|[T6.3 最终](RS-T6.3-performance.md)|原生 ARM64 / x86_64 分别在同一作业内比较 021389c 与 b58468c。无插桩不同键四槽六组写吞吐比中位数 1.057 / 1.350。百万项 16 槽短周期热点批长 256 写 27.330 / 28.757 M项/s，分别为 5.723 / 6.858 倍。相同规模批长的三快一慢 P9 快槽交付 4.418 / 4.791 M键/s。交付键数受合并影响，不能按写入数推算|
|[T6.3 稳定性](RS-T6.3-stability.md)|ARM64 两轮各 300 秒，4,233,802,809 次写、42,297 次慢槽恢复，退出版本差均为零，首尾 RSS 窗口中位数未增长。额外 112,401 次并发注册衔接，20 轮 520 项次重复测试。历史首轮共用构建目录的不可确认结果仍排除|

**非阻断限制**：ARM64 十万项 P9 单条写约下降 11%，x86_64 百万项混速批长 64 写 P99.9 从 3.41 升至 3.94 ms。测试未规定业务 SLA。两次五分钟混合长测只支持该窗口内的稳定性判断，未证明多日生产稳态或 x86_64 同等时长的资源趋势。以上结果没有跨架构合算，也没有把诊断吞吐计入无插桩基准。
