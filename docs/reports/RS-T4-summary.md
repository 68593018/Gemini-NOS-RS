# RS-T4 数据并发访问及批量处理交付报告

**READY，提交架构审核。** V1～V33 通过。开发止于 RS-T4，未启动 RS-T5。

## 版本与验证证据

开始前本地 main、origin/main、远端 main 均为 a713ff9a01f8a250aae54fc515c41ca497a18c11，工作区干净。[实现及设计 cf23ddc8ec4ba290f8d7b65cbca1210a9f12fca0](https://github.com/68593018/Gemini-NOS-RS/commit/cf23ddc8ec4ba290f8d7b65cbca1210a9f12fca0) 已推送 main，经 fetch 和 ls-remote 核对一致。下列测试和性能证据均对应此实现。本报告与原始数据在后续归档提交中，归档提交的 SHA 与运行状态可从 [main 提交记录](https://github.com/68593018/Gemini-NOS-RS/commits/main/) 和 [Verify](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml) 核对。

- [实现提交 CI 52295781298](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52295781298) 的 ubuntu-24.04（x86_64）和 ubuntu-24.04-arm（ARM64）均 success。
- [本地 ARM64 统一验证原始日志](evidence/RS-T4/verify.log) 包含格式、全目标检查、Clippy 拒绝警告、5 个单元、34 个集成和 16 个文档测试、Release 构建及 API 文档。文档测试另跑一次不重复计数。verify.sh 用独立 timeout 180s 包住 workspace 测试。性能程序另行通过全特性 Clippy 检查。
- [设计与约束](../architecture/data/RS-T4-design.md) · [性能分析与原始数据](RS-T4-performance.md) · [共享表](../../crates/platform/src/data/shared.rs) · [订阅](../../crates/platform/src/data/subscription.rs) · [批量集成测试](../../crates/platform/tests/batch.rs)

## 实际交付及公开接口

默认 data API 增加 6 项，累计 40 项。按公开类型、trait、自由函数及固有方法计，不重复计模块、重导出、枚举成员、trait 内部成员与实现。根常量 VERSION 未变。另有仅测试或显式 bench-metrics 特性下可用的隐藏诊断函数 metrics::take。

- ReadHandle::with_entries 和 with_all 借用逐项回调，返回同一读锁内的 Result<u64, Poisoned>。
- Mutation<K,V> 与 Outcome<V> 分别表示操作和结果。WriteHandle::apply_batch 消费操作向量，返回 Result<Vec<Outcome<V>>, Poisoned>。单表按序执行，允许部分成功，正常读者只见完整批次边界。
- WriteHandle::upsert_if_changed 返回 Result<bool, Poisoned>，仅该方法增加 Entry: PartialEq。相等时保留原对象，返回 false。

## 代码量与依赖

运行 `python3 scripts/platform-lines.py a713ff9 cf23ddc`，统计 Platform Rust 非空物理行，按净变化计算。诊断计数代码在源码内按生产行计入。独立 Markdown、日志及外部工具未混入。

| 类别 | 基线 | 净增 | 累计 |
|---|---:|---:|---:|
| 生产逻辑 | 439 | 124 | 563 |
| 文档与注释 | 133 | 16 | 149 |
| 单元测试 | 146 | 68 | 214 |
| 集成测试 | 828 | 331 | 1159 |
| 文档测试 | 86 | 6 | 92 |
| 工具生成 | 0 | 0 | 0 |
| 合计 | 1632 | 545 | 2177 |

测试合计净增 405，累计 1465。性能工具以 wc -l 单列，tools/data-bench.rs 173 行、scripts/data-bench.py 59 行、scripts/data-bench.sh 21 行，共 253 行（含空行）。cargo tree --locked 核对直接第三方依赖 1 个 Tokio 1.55.1，传递依赖 1 个 pin-project-lite 0.2.19，增量均为零。生产仅 sync，开发启用 rt-multi-thread 和 time。

## 自动化验收

每行所列编号均通过。下表使用日志中可检索的测试名或前缀。并发用屏障、已轮询至 Pending 的 Future、Waker 与线程汇合建立先后关系。

| 编号 | 验收依据 |
|---|---|
| V1、V2、V3、V4 | mixed_results_borrow_non_clone_and_scan 核对重复及缺失键、非 Clone 借用、全表内容和版本。with_entries 编译反例验证借用边界 |
| V5、V6、V7、V8 | 同一混合测试逐项匹配新增、更新、两类 Upsert、删除及旧值 |
| V9、V10、V11、V12、V13 | 同一测试核对顺序、拒绝值、原值、缺失删除、空批及重复键 |
| V14 | conditional_writes_exclude_readers_during_check_and_change 在批内两次探测写锁，readers_registration_and_resync_during_batch 核对最终视图 |
| V15、V16 | mixed_results 核对 9 项中 6 次成功。locks_registration_notifications_and_mid_batch_wrap 从 MAX−1 跨零至 1，两个槽均要求重同步 |
| V17、V18 | independent_tokio_consumers_and_slow_overflow 逐轮核对完整键集、重复合并、删除键与截止版本 |
| V19 | locks_registration_notifications_and_mid_batch_wrap 核对每批一把表锁、一次快照、每槽一次登记和通知，空批与失败零通知。resync_holding_read_lock_then_batch_wakes_after_unlock 的 Waker 解锁后读版本 |
| V20、V21 | independent_tokio_consumers_and_slow_overflow 中 3 个消费者各收 100 批，慢槽容量 2 单独溢出并恢复 |
| V22、V23 | readers_registration_and_resync_during_batch、resync_holding_read_lock_then_batch_wakes_after_unlock 和原 registration_gap_and_sync_races_preserve_final_state 覆盖读写两种顺序与注册边界 |
| V24、V25 | explicit_suppression_preserves_original_and_plain_upsert_still_changes 验证等价对象不替换、不同值发布及普通写仍推进。槽计数验证抑制无通知 |
| V26 | mixed_results 使用无 PartialEq 的 Value |
| V27 | panic_wakes_waiter_and_drops_unexecuted_inputs 验证中毒、唤醒、拒绝后续访问和剩余输入析构 |
| V28 | readers_registration_and_resync_during_batch 的三读者、独立表访问及原 shared_table 测试 |
| V29 | independent_tokio_consumers_and_slow_overflow 在双工作线程运行时中读字段后释放锁，再让出执行权并计算 |
| V30 | million_exact_values 分千项写入，对每个键校验 k XOR 123 和最终版本 |
| V31 | 原 interchangeable_storage_without_hash_or_default 与扩展 Probe 批写覆盖自定义后端和无 Clone、Hash、Eq 键 |
| V32 | 两次独立 Release 全矩阵执行，分别保存预热、三轮原始数据、中位数和日志 |
| V33 | 原有 RS-T0～T3 统一验证及双架构 Verify 全部通过 |

## 性能、架构审核与限制

双核 ARM64 上 10 万项、4 订阅者的批长 64 相对单写吞吐比两次为 2.05 和 2.02。首轮槽登记与通知各从 400,000 降到 6,252。受控积压下两组各恢复任务 4 次、消费 4 批。吞吐量不能外推为实时任务延迟。详细矩阵、CPU、峰值内存和读分位见性能报告。

沿用强类型、单写句柄、每表一份数据与锁、槽弱引用和有界集合。发布在写锁内完成，唤醒在解锁后。版本回绕、溢出、panic 及注销路径核查后，未发现数据遗漏或丢失唤醒。无自研 unsafe、逐项锁、跨表协调、额外表任务或新容器。长批、慢比较和全表遍历会延长等待，批内暂存空间随输入增长。标准锁公平性及进程异常终止仍受系统限制。

建议架构审核通过后由 RS-T5 单独定义配置校验、提交边界与失败处理需求。性能专项留至 RS-T6。
