# RS-T2 公共数据共享访问及所有权管理

## 交付范围与文件

RS-T1 基线 `951f59bf5c38bdbe84823ec23f22c05531b3ba81` 经 fetch、ls-remote 和本地 HEAD 三方核对，开始时工作区干净。实现提交 [69695e67f14481f9122b83eba626d245290fcbbb](https://github.com/68593018/Gemini-NOS-RS/commit/69695e67f14481f9122b83eba626d245290fcbbb) 已推送至 main，验收时本地、origin/main 和 GitHub 分支头一致。

| 文件 | 变更 |
|---|---|
| crates/platform/src/data/mod.rs | 声明模块并导出共享接口，独立 Table 逻辑未变 |
| [shared.rs](../../crates/platform/src/data/shared.rs) | 新增共享句柄、锁错误、编译反例和临界区测试 |
| [shared_table.rs](../../crates/platform/tests/shared_table.rs) | 新增八个集成测试 |
| [platform-lines.py](../../scripts/platform-lines.py) | 以 Git 版本为输入的代码量统计工具 |
| README.md、[RS-T2-design.md](../architecture/data/RS-T2-design.md) | 更新入口，新增设计和限制说明 |
| docs/reports/RS-T2-summary.md、[RS-T2-69695e6.log](evidence/RS-T2-69695e6.log) | 交付报告与未修改的验证日志 |

## 接口和架构审查

`nos_platform::data` 新增 **13 项公开声明**，按 4 个类型、1 个自由函数和 8 个固有方法计算。枚举变体、重导出和 trait 实现不重复计数。另有 ReadHandle 的 Clone 实现。

- share_table 消费 Table，返回 (WriteHandle, ReadHandle)，每实例一份 Arc<RwLock<Table<S, B>>>。
- ReadHandle 的 with_entry、contains、len、is_empty 返回 Result<R, Poisoned>。读取仅在回调内借用，读者手动实现 Clone 以免引入模型 Clone 约束。
- WriteHandle 不可克隆，四个方法均要求独占借用。insert、update 返回 Result<(), SharedWriteError<V>>，区分 Poisoned 与 Rejected(WriteError<V>)。upsert、remove 返回 Result<Option<V>, Poisoned>。
- Poisoned 与 SharedWriteError 是两个错误类型。中毒时拒绝访问，输入按值释放，不尝试修复。没有可变引用、守卫或底层对象的公开出口。

仅使用标准库。cargo tree --locked 仅列 nos-platform 0.1.0，第三方 Rust 依赖为 0，Cargo.lock 和清单未改。工作区维持 unsafe_code = "forbid"。无业务模型依赖、每项锁、任务、注册中心、运行期授权、订阅、版本或事务。共享层沿用 RS-T1 双查询。

## 代码量基线

在仓库根目录用 Python 3 标准库执行 `python3 scripts/platform-lines.py 951f59b 69695e6`。后续替换两个提交参数即可复算。

| Platform Rust 非空物理行 | RS-T1 | RS-T2 增量 | 当前累计 |
|---|---:|---:|---:|
| 自研生产逻辑 | 112 | 88 | 200 |
| 文档及注释 | 62 | 42 | 104 |
| 单元测试 | 15 | 68 | 83 |
| 集成测试 | 233 | 231 | 464 |
| 文档测试 | 39 | 33 | 72 |
| 工具生成代码 | 0 | 0 | 0 |
| 合计 | 461 | 462 | 923 |

仅统计 Git 跟踪的 crates/platform 下 .rs 文件。本次 Rust 无删行，净增即新增。测试共新增 332 行，累计 619 行。整行 // 注释和文档围栏归注释，围栏中的代码归文档测试，含代码的行只计一次。tests/ 归集成测试，src 中末尾 #[cfg(test)] 模块归单元测试。generated/ 或 .generated.rs 独立统计。当前源码符合该布局，若引入块注释、非测试围栏或其他布局需更新规则并回算基线。独立 Markdown、构建输出、日志和 54 行 Python 工具不计入 Platform Rust。

## 自动化证据与验收

Ubuntu 26.04.1 LTS，Linux ARM64，Rust stable 1.101.0、Cargo 1.101.0。运行原版 `./scripts/verify.sh`，本地日志 `target/verification/20261228T120129Z-ZZrpeR.log` 归档于上方链接。2 个单元测试、17 个集成测试、3 个正向文档测试、11 个编译反例，共 33 个独立测试通过。文档复跑不重复计数。

| 项目 | 结果 | 证据 |
|---|---|---|
| V1 创建 | 通过 | writes_keep_table_semantics 验证空表及初始权限 |
| V2 保留内容 | 通过 | existing_non_clone_entries_are_borrowed_from_one_table 检查转换前的两个值 |
| V3 多读者 | 通过 | 同一测试比较两个句柄读到的表项地址 |
| V4 写入可见 | 通过 | 两个读者都读到更新后的字段 |
| V5 只读 | 通过 | compile_fail，读者调用 insert 触发 E0599 |
| V6 禁止提升 | 通过 | compile_fail，读者 into 写者触发 E0277 |
| V7 写权限唯一 | 通过 | compile_fail，克隆写者触发 E0599 |
| V8 转移 | 通过 | compile_fail，移走后复用触发 E0382。另有跨线程移交成功测试 |
| V9 规格隔离 | 通过 | compile_fail，同键值类型的不同规格句柄触发 E0308 |
| V10 非 Clone | 通过 | Label 和 Labels 均未实现 Clone |
| V11 共享借用 | 通过 | 检查原始 String 缓冲地址和表项地址。shared.rs 的 clone 只克隆 Arc，with_entry 直接调用 table.get |
| V12 并行读 | 通过 | simultaneous_readers_and_independent_tables 用屏障确认三名读者同时持锁 |
| V13 并发读写 | 通过 | racing_reads_and_writer_transfer 用屏障协调 128 轮竞争与写后读取 |
| V14 条件原子性 | 通过 | conditional_writes_exclude_readers_during_check_and_change 在四个同步点检测 WouldBlock。源码确认每次调用只有一把写守卫，拒绝路径另有集成测试 |
| V15 隔离 | 通过 | 一张表被读者持有时，另一同规格表写入成功且内容独立 |
| V16 借用范围 | 通过 | compile_fail，escape 试图返回临时借用时生命周期检查失败 |
| V17 写者释放 | 通过 | 跨线程写者退出后仍可读取最终值 128 |
| V18 释放 | 通过 | last_handle_releases_each_table_independently 分别以写者、读者为最后句柄，析构计数 0→1→2 |
| V19 中毒 | 通过 | write_panic_poisons_only_its_table 在更新时让旧值析构 panic，检查全部读写入口及另一实例。read_panic_releases_without_poisoning 验证读异常 |
| V20 后端 | 通过 | 临界区测试采用非 Hash 键与测试专用 Probe 存储 |
| V21 规模 | 通过 | three_readers_check_every_one_of_100000_entries 写者释放后 3 名读者各核对 10 万条 |
| V22 回归 | 通过 | fmt、check、Clippy、工作区测试、文档测试、Release、doc 全部成功，保留 T0、T1 用例 |

## CI、限制与交付结论

[Verify #6](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52290621925) 已完成。[ARM64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52290621925/job/161713008113) 和 [x86_64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52290621925/job/161713008539) 作业均成功，各有七项命令通过记录。工作流和验证脚本未改动。

读回调须短小且禁止重入，类型系统无法限制执行时长。测试中的屏障仅用于验证持锁情况。标准锁不保证公平或实时性。写者释放后不能重新授权，中毒后没有恢复入口。10 万条用例只证明功能正确。未设计共享遍历或跨调用一致快照。

建议 RS-T3 审核成功写入产生变化集合的边界，明确失败操作不产生变化，并设计增量衔接、慢读者和失步重同步测试。并发优化与批处理留给 RS-T4。

**READY**。V1～V22 及实现提交的双架构验证已通过。报告与日志单独归档，归档提交 SHA 可用 `git log -1 --diff-filter=A --format=%H -- docs/reports/RS-T2-summary.md` 获取。归档本身的 CI 在成文时尚未验证，最终远端核对和运行结果随交付回执提供。停止开发，等待架构审核，未启动 RS-T3。
