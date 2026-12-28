# RS-T1 强类型表交付报告

## 范围与变更

从 main 的 RS-T0 基线 `3ca58e023281fb923a91947c7d80f53fa6c35d67` 开始，本地、远端一致且工作区干净。实现与设计提交为 [546b8466f2bf4fecc08c55af004ee754985697e4](https://github.com/68593018/Gemini-NOS-RS/commit/546b8466f2bf4fecc08c55af004ee754985697e4)，已推送并核对 origin/main。

| 文件 | 内容 |
|---|---|
| crates/platform/src/lib.rs | 导出 data 模块 |
| crates/platform/src/data/mod.rs | 规格、表、错误及可执行文档 |
| crates/platform/src/data/storage.rs | 存储契约与标准 HashMap 实现 |
| crates/platform/tests/table.rs | 两类网络测试模型、测试后端、生命周期和规模测试 |
| .github/workflows/verify.yml | checkout 与 upload-artifact 从 v4 升至 v6 |
| README.md | 更新工程能力和文档入口 |
| [设计文档](../architecture/data/RS-T1-design.md) | 类型、操作语义、所有权、扩展边界 |
| docs/reports/RS-T1-summary.md 与 [原始日志](evidence/RS-T1-546b846.log) | 验收记录与证据 |

按基线到实现提交的 git diff --numstat，7 个文件增加 543 行、删除 3 行。Rust 文件增加 496 行，其中库入口 2 行、data 模块 235 行（含注释、空行和文档测试）、集成测试 259 行。归档报告和日志另计。Cargo.lock 未变化，cargo tree --locked 只有 nos-platform 0.1.0，第三方 Rust 依赖为零。

## 实际公开 API

命名空间为 `nos_platform::data`，原 VERSION 保留。

- TableSpec 提供 Key、Entry、NAME。Storage 提供 Key、Entry 及 get、contains、insert、remove、len、is_empty、iter。Storage::insert 允许替换并返回旧值。
- Table<S, B> 默认使用标准 HashMap。new 与 Default 要求 B: Default，with_storage 移入指定后端。get 和 iter 只读借用，contains、len、is_empty 查询成员与数量。
- Table::insert 与 update 返回 Result<(), WriteError<V>>。重复插入返回 AlreadyExists(V)，缺失更新返回 Missing(V)，均保留原状态。成功更新释放旧值。upsert 与 remove 返回 Option<V>，分别表示被替换和被删除的值。

## 自动化验收

在 Ubuntu 26.04.1 LTS、Linux ARM64、Rust stable 1.101.0、Cargo 1.101.0 上执行未改动的 `./scripts/verify.sh`。本地原文件为 `target/verification/20261228T115352Z-3zzVEP.log`，归档副本见上方链接。1 个单元测试、9 个集成测试、2 个正向文档测试和 5 个编译失败测试通过。单独复跑的文档测试不重复计数。

| 编号 | 结果 | 可复查的测试或证据 |
|---|---|---|
| V1 创建 | 通过 | empty_and_missing 检查空表 |
| V2 新增 | 通过 | conditional_writes_preserve_original_on_failure 首次写入 |
| V3 重复新增 | 通过 | 同一测试检查 AlreadyExists 和原值 |
| V4 读取 | 通过 | 同一测试检查完整字段 |
| V5 缺失键 | 通过 | empty_and_missing 返回 None 与 false |
| V6 更新 | 通过 | 条件写测试将 MTU 从 1500 改为 1600 |
| V7 非法更新 | 通过 | 条件写测试检查 Missing、缺失键与总数 |
| V8 Upsert | 通过 | upsert_and_remove_return_owned_entries 检查 None 和旧值 |
| V9 删除 | 通过 | 同一测试移出最新值 |
| V10 重复删除 | 通过 | 同一测试返回 None，表为空 |
| V11 遍历 | 通过 | iteration_matches_contents_in_any_order 比对排序后的键值对 |
| V12 数量 | 通过 | 空表、替换、删除和规模测试覆盖 len 与 is_empty |
| V13 隔离 | 通过 | independent_models_and_instances 检查接口表、路由表与同规格独立实例 |
| V14 强类型 | 通过 | compile_fail 覆盖错误键、值、后端和相同字段的不同规格 |
| V15 非 Clone | 通过 | InterfaceEntry 与 RouteEntry 均无 Clone |
| V16 后端 | 通过 | interchangeable_storage_without_hash_or_default 使用无 Hash、Eq 的 Id 与 Linear |
| V17 借用 | 通过 | non_clone_entry_is_borrowed_in_place 比对缓冲和引用地址，另有借用冲突反例。见 data/mod.rs:108 和 data/storage.rs:44 |
| V18 规模 | 通过 | hundred_thousand_entries 对 100,000 个键逐一插入、读取、更新、移出并检查删除结果 |
| V19 释放 | 通过 | drop_follows_ownership 分阶段核对 5 个值的释放次数 |
| V20 回归 | 通过 | fmt、check、Clippy、test、文档测试、Release、doc 全部成功 |

## CI 与架构复核

[Verify #4](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52289438921) 的 [ARM64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52289438921/job/161709058137) 和 [x86_64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52289438921/job/161709058500) 均成功，两份作业日志各有七项 Cargo 成功记录，未发现 Node.js 20 弃用警告。[checkout v6](https://github.com/actions/checkout/blob/v6/action.yml) 与 [upload-artifact v6](https://github.com/actions/upload-artifact/blob/v6/action.yml) 声明使用 Node.js 24。触发条件、矩阵、验证脚本和日志上传策略保持不变。

生产实现仅同步操作，工作区禁止 unsafe。未引入动态寻址、共享句柄、锁、通知、版本、批量接口或网络业务。Linear 和 Rc 计数器仅在测试中。条件写可能两次查询，遍历无顺序保证。相同底层类型的业务键要靠独立 newtype 区分。10 万条测试不代表性能结论。

建议 RS-T2 先定义写者归属、受限读写访问、失效与释放规则，验证未授权写入和借用边界。订阅、并发批量处理分别留在 RS-T3、RS-T4。

## 结论与最终提交

**READY**。V1～V20 和双架构 CI 已通过。RS-T1 在此停止，等待架构审核，未启动 RS-T2。

最终归档提交仅增加本报告和原始日志。其完整 SHA 由[本报告的创建提交](https://github.com/68593018/Gemini-NOS-RS/commits/main/docs/reports/RS-T1-summary.md)标识，可运行以下命令精确取回。归档提交的独立 CI 在成文时尚未验证，实际结果随最终交付回执提供。

```bash
git log -1 --diff-filter=A --format=%H main -- docs/reports/RS-T1-summary.md
```
