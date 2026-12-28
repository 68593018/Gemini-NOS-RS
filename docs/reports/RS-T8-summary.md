# RS-T8 工程重构及基础契约分离

**CONDITIONAL READY**。功能与架构验收通过，V18 性能保留一项未完全解释的风险。RS-T8 停止开发，等待架构审核，未启动 RS-T9 或任何业务实现。

## 交付概览

- 基线 `b9be2b0b05f763c73c7844a4cd061465f532bc9b`。实现提交 `0bd9856304812c3256ae05eca7cafd578a0ac3d7`，GitHub [Verify 52405776730](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52405776730) ARM64 与 x86_64 成功。最终文档归档提交可用 `git log -1 --diff-filter=A --format=%H -- docs/reports/RS-T8-summary.md` 定位。推送后实测的最终 Commit、Run ID 与远端状态见交付回执。
- 工程从单一 crates/platform 扩展到 crates 下 contract、platform、model、network、management 五个库及 products/router 一个二进制。保持一个仓库、一个锁文件。Router 打印版本后退出。没有 Tokio Runtime、业务 Task、网络连接或 CLI 启动。
- 默认内部依赖只有 Platform → Contract。Model 的可选 test-model 特性引用 Contract，Router 的测试引用 Model 和 Platform。Network 与 Management 仅声明职责。原样迁出 TableSpec、Validate 并经 data 与 config 模块重导出，原调用者无需改动。
- 原 76 项完整保留，新增 3 项，Debug 和 Release 各 79 项通过。非测试源码 971 → 976 行，扣除诊断后 888 → 893 行，测试及夹具增加 74 行，scripts 增加 42 行。第三方依赖新增 0，含开发特性的 13 个外部锁文件条目保持一致。
- [V1～V25 逐项结果](RS-T8-verification.md)中 V1～V17、V19～V25 通过，V18 已完成测量并保留限制。没有以未执行结果代替通过的项目。

## 性能与限制

ARM64 同机配对使用 Release，首轮每组预热一次、实测三次。计数版单写查询 14.947 → 15.167 M项/s，批长 64 更新 13.306 → 12.639 M项/s，配置提交 14,135 → 14,397 次/s。无插桩 16 槽、16 热点键、批长 256 写 19.352 → 19.383 M项/s。16 槽并发消费场景的首轮写入回落在交替复测中未稳定复现。

四读者竞争下，10 万项写入首轮 5.131 → 2.481 M项/s，平衡顺序复测每版 48 次后为 4.470 → 3.863 M项/s（约 −13.6%），百万项每版 12 次后约 −1.9%。锁计时未充分解释差值，不能判定性能无回退。保留 RS-T6.3 与 RS-T7 的长尾、全量扫描阻塞写入和长期生产稳定性限制。x86_64 完成原生完整回归，未测本轮性能。未开展优化或重复完整性能矩阵。

## 交付文件

[设计与依赖边界](RS-T8-design.md) · [迁移、规模与性能](RS-T8-migration-report.md) · [验证矩阵](RS-T8-verification.md) · [原始证据与复核程序](evidence/RS-T8/) · [README](../../README.md) · [架构](../architecture/software-architecture.md) · [路线](../development/roadmap.md)。代码、测试与脚本的逐文件清单见[迁移记录](evidence/RS-T8/migration.log)。
