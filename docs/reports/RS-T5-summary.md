# RS-T5 强类型配置数据中心交付报告

**READY，提交架构审核。** V1～V36 全部通过。实现止于 RS-T5，未启动 RS-T6。

## 提交与证据

开始前工作区干净，main、origin/main、远端 main 均为 `af8194bea266b4ccd0d40a2df31649017ad8e5c8`。实现及设计提交 [6f272813d32452b9c412aa951bddb29486abadb4](https://github.com/68593018/Gemini-NOS-RS/commit/6f272813d32452b9c412aa951bddb29486abadb4) 包含 Cargo.lock，推送后再次核对三者一致。本报告与日志单独归档，未改变实现。[main 提交记录](https://github.com/68593018/Gemini-NOS-RS/commits/main/) 和 [Verify 记录](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml) 可核对归档版本。

- [本地 verify.sh 原始日志](evidence/RS-T5/verify.log) 来自 Ubuntu 26.04.1 ARM64、Rust 1.101.0。格式、全目标检查、Clippy 拒绝警告、测试、文档测试复跑、Release 构建及 API 文档全部通过。
- [实现提交 CI 52302547251](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52302547251) 两项均 success。已归档 [ARM64](evidence/RS-T5/arm64.log) 和 [x86_64](evidence/RS-T5/x86_64.log) 的 verify.sh 输出，提取自对应作业的 Log 行至 Verification complete，移除 Actions 逐行时间前缀。
- 三个环境各通过 11 个单元测试、42 个集成测试和 18 个文档测试，合计 71 个。相对 RS-T4 新增 16 个。单独复跑的文档测试不重复计数。沿用 workspace 进程级 180 秒超时。
- [设计及失败语义](../architecture/config/RS-T5-design.md) · [配置实现](../../crates/platform/src/config/mod.rs) · [持久化与故障注入测试](../../crates/platform/src/config/persistence.rs) · [配置集成测试](../../crates/platform/tests/config.rs) · [数据驱动链路](../../crates/platform/tests/config_dataflow.rs)

## 交付范围与公开 API

新增 nos_platform::config。按 RS-T4 的类型、trait、自由函数及固有方法口径，新增 7 个类型或 trait 和 13 个方法，共 20 项。默认 data 与 config 合计 60 项。模块、重导出、枚举变体、trait 成员、根常量及仅特性启用的测量接口不另计。

| 类型 | 接口及语义 |
|---|---|
| Validate | 业务提供关联 Error 和 validate(&self)，返回 Result<(), Error> |
| Config<C> | new 校验初值，snapshot 共享 Arc，begin 克隆候选，commit 按基线发布，rollback 用旧值生成新提交，subscribe 订阅完整视图 |
| Config<C> 的文件接口 | save(&Path) 返回保存的 u64 版本，load(&Path, Option<C>) 恢复新中心 |
| Transaction<C> | base_version 读取基线，edit 返回 &mut C，丢弃即取消 |
| Snapshot<C> | version 与 value 读取对应版本和值，仅暴露共享引用 |
| Subscription<C> | 异步 next 返回 Option<Arc<Snapshot<C>>>，允许跳过中间版本 |
| CommitError<E> | Invalid、Conflict、ForeignCenter、VersionExhausted |
| StartupError<E> | Io、Invalid、Corrupt、UnsupportedFormat、Json、LossyEncoding、SavePoisoned、DirectorySync |

## 代码量和依赖

[三方哈希、统计脚本、依赖树和声明清单](evidence/RS-T5/inventory.log)。执行 `python3 scripts/platform-lines.py af8194b 6f27281`，统计 Git 中 Platform Rust 非空物理行。Markdown、日志和编译目录不计。

| 类别 | RS-T4 | 本次净增 | 累计 |
|---|---:|---:|---:|
| 生产逻辑 | 563 | 276 | 839 |
| 文档与注释 | 149 | 29 | 178 |
| 单元测试 | 214 | 240 | 454 |
| 集成测试 | 1159 | 308 | 1467 |
| 文档测试 | 92 | 10 | 102 |
| 工具生成 | 0 | 0 | 0 |
| 合计 | 2177 | 863 | 3040 |

测试净增 558，累计 2023。工作区第三方直接依赖由 1 增至 3，含开发特性的传递依赖由 1 增至 10，生产依赖树为 3 个直接和 5 个传递包。按包名去重。

- 新增 serde 1.0.230 用于强类型序列化契约，serde_json 1.0.157 用于载荷编解码，启用 float_roundtrip。传递依赖 serde_core 提供核心接口，itoa、zmij 用于数字格式化，memchr 用于字节查找。
- 测试模型启用 serde 的 derive，带入 serde_derive、proc-macro2、quote、syn 和 unicode-ident，负责解析及生成派生实现。未提交生成源码。
- Tokio 1.55.1 沿用生产 sync 和开发 rt-multi-thread、time，保留 pin-project-lite。未增加其他直接依赖或独立 crate。

## 自动化验收

每行编号均通过。测试名可直接在原始日志中检索。并发使用屏障、单次通道、显式 Pending 轮询、Waker 与线程汇合，没有靠延时断言正确性。

| 编号 | 测试及检查内容 |
|---|---|
| V1～V5 | initial_candidate_cancel_commit_and_foreign_identity 验证强类型构造、拒绝非法初值、候选编辑不可见、取消保留同一快照 |
| V6、V7 | 同一用例在一笔事务修改区间与引用，核对完整值、返回快照及版本，拒绝异中心事务与回退 |
| V8～V10 | validation_and_conflict_leave_running_and_watch_unchanged 分别拒绝单字段、范围、引用和总量错误，核对原快照身份 |
| V11 | publication_during_validation_rejects_stale_candidate 暂停校验，让同基线另一事务先发布，恢复后返回 Conflict |
| V12、V13 | initial_candidate 和 validation_and_conflict 核对成功含等值提交推进，取消、校验失败、冲突不推进 |
| V14 | reject_corruption_incompatible_invalid_and_handle_exhaustion 从最大版本恢复，提交返回 VersionExhausted 且版本保持 |
| V15～V17 | concurrent_readers_only_see_complete_revisions 四读者共享初始 Arc，500 轮并发核对版本与多域值，初始快照保持有效 |
| V18～V20 | latest_cancel_rollback_close_and_release 检查订阅发布、后注册当前版本、快慢消费者共享同一最新快照 |
| V21 | validation_and_conflict 在每次失败后轮询 next 仍为 Pending |
| V22 | latest_cancel 和 closing_wakes_already_waiting_consumer 验证取消、重新等待、关闭唤醒及排空最后版本 |
| V23、V24 | startup_default_save_commit_rollback_and_restart 验证显式 Save、版本不推进、未保存提交不进入 Startup |
| V25 | every_save_stage_and_directory_uncertainty 覆盖五阶段注入、真实 rename 失败及目录同步不确定性。lossy_serialization 拒绝有损编码 |
| V26 | overlapping_saves_choose_snapshot_under_save_lock 在首次 rename 前暂停并验证保存锁，期间提交新版本，核对两次保存顺序和磁盘最终值 |
| V27、V28 | startup_default 验证冷启动恢复版本并继续推进、缺失文件无默认值及有效与无效默认值 |
| V29、V30 | reject_corruption 逐字节翻转、逐长度截断，构造校验完整但格式不兼容、JSON 非法、模型非法的文件。process_exit_before_rename 验证残留处理 |
| V31、V32 | rollback_revalidates_before_publishing 检查校验调用，latest_cancel 核对回退新版本与通知，startup_default 核对没有自动保存 |
| V33、V34 | successful_commit_precedes_business_and_public_state 用信号延迟模拟业务，确认 Commit 已返回且状态表仍空，再经配置订阅、计算、WriteHandle、状态订阅及重读核对来源版本和值 |
| V35 | latest_cancel 通过 Weak 检查快照随事务和订阅释放。两个编译反例拒绝修改快照与二次提交 |
| V36 | 三份 verify.sh 日志均覆盖 RS-T0～T4 的 55 个既有测试，未修改既有数据实现、性能工具或 CI 标准 |

## 架构审核与已知限制

配置和公共状态分离。watch 内的 Arc 是唯一 Running，锁内核对基线并替换版本与值，锁外校验，无异步持锁等待。配置提交不保证业务执行成功。无自研 unsafe、额外 Actor、调度器、动态注册、数据库、协议、跨表事务或业务编排。

- 使用者必须保证配置的共享引用只读、克隆可独立编辑。begin 和回退各克隆一次完整模型，旧快照由持有者延长寿命。
- 仅 save 额外要求 Serialize、DeserializeOwned 及 PartialEq，用于写前往返检查。保存是阻塞操作，按中心排队。一个 Startup 目标由一个活动中心独占，依赖可信稳定的本地目录。CRC 用于意外损坏检测。
- 目录同步失败时新文件已可见，重启持久性不确定。实际执行了 rename 前子进程退出和故障注入，未验证真实断电。未保存版本冷启动可能丢失。无持久化历史和跨格式迁移。

等待架构审核。
