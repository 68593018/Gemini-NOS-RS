# RS-T3 数据订阅及变化集合交付报告

## 范围与 Git 基线

起点为 main 的 `1b1f6b54df3d8af1d9d11ade90d13e2fe0acc474`。开始前经 fetch、ls-remote 及本地 HEAD 核对，工作区干净。[实现提交 6d2f1fa47cc7062d0051721679487775a7f26e6f](https://github.com/68593018/Gemini-NOS-RS/commit/6d2f1fa47cc7062d0051721679487775a7f26e6f) 已推送并核对本地、origin/main、GitHub 远端一致。

| 文件 | 实际内容 |
|---|---|
| crates/platform/Cargo.toml、Cargo.lock | 最小 Tokio 特性和锁定版本 |
| crates/platform/src/data/mod.rs、[shared.rs](../../crates/platform/src/data/shared.rs) | 导出订阅接口，共享写入、版本、写者关闭与回绕测试 |
| [src/data/subscription.rs](../../crates/platform/src/data/subscription.rs) | 独立有界集合、唤醒、重同步与释放测试 |
| [tests/subscription.rs](../../crates/platform/tests/subscription.rs) | 10 个集成测试 |
| README.md、[RS-T3-design.md](../architecture/data/RS-T3-design.md) | 文档入口与完整设计 |
| docs/reports/RS-T3-summary.md、[原始验证日志](evidence/RS-T3-6d2f1fa.log) | 本报告和脚本输出 |

## 实际公开 API

沿用 RS-T2 的计数方法。新增 **6 项**，包括两个类型和四个固有方法，枚举成员与重导出不另计。

- ReadHandle::version() 返回 Result<u64, Poisoned>。ReadHandle::subscribe(NonZeroUsize) 返回 Result<Subscription<S, B>, Poisoned>，仅订阅要求键可 Clone、Eq、Hash。
- Subscription<S, B> 是单消费者对象。resync(&mut self, visit) 同步借用遍历并返回 Result<u64, Poisoned>。异步 next(&mut self) 返回 Result<SubscriptionUpdate<S::Key>, Poisoned>。
- SubscriptionUpdate<K> 的 Changes 携带 HashSet<K> 和截止版本，ResyncRequired 要求全量同步，Closed 表示正常关闭。中毒由外层错误表达。

## 代码量与依赖

在仓库根目录执行 `python3 scripts/platform-lines.py 1b1f6b5 6d2f1fa`。布局适用原统计规则，未修改脚本。统计 Git 中 Platform Rust 非空物理行，文档围栏内代码归文档测试，独立 Markdown 与日志不计入。增量为净变化，含原写入路径替换。

| 类别 | RS-T2 | 本次净增 | Platform 累计 |
|---|---:|---:|---:|
| 自研生产逻辑 | 200 | 239 | 439 |
| 文档与注释 | 104 | 29 | 133 |
| 单元测试 | 83 | 63 | 146 |
| 集成测试 | 464 | 364 | 828 |
| 文档测试 | 72 | 14 | 86 |
| 工具生成代码 | 0 | 0 | 0 |
| 合计 | 923 | 709 | 1632 |

测试代码净增 441 行，累计 1060 行。通过 `cargo tree --locked -e features` 核对直接第三方依赖 1 个，为 Tokio 1.55.1。生产仅 sync 提供 Notify，测试另启用 rt 和 time 用于当前线程运行时及超时。未启用默认特性或 full。传递依赖 1 个，为 Tokio 所需的 pin-project-lite 0.2.19。两者均已锁定，未引入其他第三方包。

## 本地验收

Ubuntu 26.04.1 LTS、Linux ARM64、Rust stable 1.101.0、Cargo 1.101.0。原版 `./scripts/verify.sh` 在干净实现提交上生成 `target/verification/20261228T121134Z-40grT2.log`，上方链接为原样归档。4 个单元测试、27 个集成测试、4 个正向文档测试、11 个编译反例共 46 个独立测试通过。文档复跑不重复计数。另将订阅集成测试连续复跑五轮，均通过。

以下证据对应集成测试文件和日志中的测试名称。异步用例使用 30 秒超时，以实际 Poll::Pending、Waker 信号、通道和线程汇合协调，不依赖 sleep。

| 项目 | 结果 | 证据 |
|---|---|---|
| V1 创建订阅 | 通过 | subscribe 文档用例及 registration_gap_and_sync_races_preserve_final_state 的首次同步请求 |
| V2 新增 | 通过 | successful_and_rejected_writes_have_exact_versions 首次新增取得版本 1 |
| V3 更新 | 通过 | 同一测试等值更新也交付键，版本 2 |
| V4 Upsert | 通过 | 新增和替换分别交付版本 3 和 4 |
| V5 删除 | 通过 | 版本 5 返回被删键，回读为空 |
| V6 失败无通知 | 通过 | 重复新增、缺失更新及缺失删除未唤醒已挂起的等待者 |
| V7 同键合并 | 通过 | independent_consumers_coalesce_and_read_latest_non_clone_values 合并同键多次修改 |
| V8 不同键完整 | 通过 | 满容量重复修改后仍精确得到两个键 |
| V9 独立消费 | 通过 | 两个消费者取出各自不同区间的集合，互不清空 |
| V10 最新权威状态 | 通过 | 回读值由 1500 经 1600 到 9000 |
| V11 非 Clone Entry | 通过 | 集成测试 Value 未实现 Clone，按字段读取 |
| V12 先通知 | 通过 | 写后调用 next 立即得到批次，多余许可不产生空批次 |
| V13 先等待 | 通过 | tokio_waiter_wakes_to_overflow_not_an_event_count 确认挂起后写入，另直接检查 Waker |
| V14 消费期间写入 | 通过 | concurrent_writes_while_consuming_detached_batch 持有首批时启动另一线程写入，次批包含重复键和新键 |
| V15 取消安全 | 通过 | cancel_before_and_after_wakeup_then_wait_again 分别在唤醒前后取消并再次等待 |
| V16 初始同步 | 通过 | 初始表含两项，注册后更新一项并删除另一项，遍历和截止版本均匹配 |
| V17 初始竞争 | 通过 | registration_gap_and_sync_races_preserve_final_state 使用独立线程覆盖注册间隙和扫描中发起的写入 |
| V18 版本推进 | 通过 | 四类成功写的版本序列及 version_wrap_requires_full_sync 的最大值回绕 |
| V19 失败不推进 | 通过 | 拒绝写和查询后仍为版本 1 |
| V20 多表隔离 | 通过 | independent_versions_and_close_after_drain_or_resync 检查实例版本 0、1 和独立关闭 |
| V21 容量上限 | 通过 | 单元测试观察容量 1 时第 2 个不同键使集合变为 None |
| V22 慢消费者失步 | 通过 | overflow_is_local_sticky_and_recoverable 中快消费者连续交付，慢消费者持续要求重同步 |
| V23 全量恢复 | 通过 | 遍历 panic 后重试恢复 32 项，随后收到版本 33 删除变化 |
| V24 恢复期间写入 | 通过 | 16 轮同步竞争包含首次同步和 15 次溢出恢复，每轮验证快照版本及下一次更新 |
| V25 释放与回收 | 通过 | dropped_subscribers_release_pending_keys_and_registry_entries 循环 128 次核对弱引用失效、列表清空 |
| V26 关闭 | 通过 | 测试等待中关闭、排空增量、最后状态同步、关闭后读者回读 |
| V27 异常关闭 | 通过 | write_panic_wakes_waiters_and_invalidates_pending_changes 在写锁内触发真实 panic，等待者被唤醒，未交付批次及后续访问均报中毒 |
| V28 10 万条 | 通过 | hundred_thousand_keys_converge 执行 20 万次修改，逐键核对 10 万个键的删除或更新结果 |
| V29 原类型兼容 | 通过 | RS-T2 的 Probe 后端与无 Clone、Eq、Hash 的 Key 仍可共享读写，RS-T1 Linear 测试通过 |
| V30 完整回归 | 通过 | 原 33 个测试和新增 13 个测试均通过，fmt、check、Clippy、test、doc test、Release、doc 均成功 |

## CI、架构复核与限制

[Verify #8](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52292229478) 已完成，[ARM64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52292229478/job/161718336478) 和 [x86_64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52292229478/job/161718336846) 均成功。两份作业日志各有七条 Cargo 验证成功记录。CI 工作流和原验证脚本没有变动。

公共表仍为唯一权威来源。所有授权写入沿同一条临界区推进版本并记录变化，唤醒在表锁释放后发生。待处理集合按订阅分别限量，取出后业务自行负责处理。同步确认在读锁内完成，等候取消不取走集合。测试与源码复核未发现丢失唤醒、最终状态遗漏或持续积压。没有自研 unsafe、全局中心、每表任务、事件总线、历史日志、事务或分布式能力。

仍需注意全量同步阻塞写者，回调不得长时间阻塞或重入。同步锁竞争可能影响异步执行线程。容量为键数量上限，不是总内存上限。变更会合并，回读可见更新的状态。锁中毒后拒绝继续使用该实例。未测定吞吐量或实时性。

建议 RS-T4 明确批次成功与部分失败的语义、版本与变化集合的可见边界，再验证多读者竞争、批量更新及资源上限。

## 结论

**READY**。V1～V30 及实现提交双架构 CI 已通过。归档提交仅加入报告和原始证据，可用 `git log -1 --diff-filter=A --format=%H -- docs/reports/RS-T3-summary.md` 取其 SHA。归档提交自身的 CI 在成文时尚未验证，最终远端状态与双架构结果随交付回执提供。

RS-T3 交付后停止开发，等待架构审核。未启动 RS-T4。
