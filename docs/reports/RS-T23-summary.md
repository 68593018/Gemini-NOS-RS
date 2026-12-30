# RS-T23 交付摘要

main 快进自 8202a49，基线为 `4887f818e710be31f4c679721ca69f8b28353397`。
生产实现提交为 `140e5ad848496992225bf89944023b6e86dc43b8`。
报告及工具归档提交由 rs-t23 分支头标识，最终 SHA 和 Run 随交付消息提供。
生产路径 config/mod.rs 增加 2 行（含空行），config/tables.rs 新增 243 行，删除 0 行。
统计包含文件内注释和 doctest，独立测试、示例、脚本、CI 和报告未计入。

新增 config::tables 模块，公开六个类型、十个显式方法和 ConfigTables 的 Default。
复用 TableSpec、目录、实例校验和借用 Reader，保留唯一 Writer。
旧业务的 begin 克隆整个模型。新 Candidate 按表和键记录原值与目标值，撤销变化时清除相应记录。
未变更键读实时 Running。没有改动 Data Core、Product 或现有业务调用。

## 测量结论

在 ARM64 双核、百万条 u64 配置上，配对测试的旧 Begin 中位数 4.52 ms，新机制 44.7 ns。
HashMap 和 BTreeMap 首次修改分别为 319.2 ns 和 446.1 ns。
HashMap 的 Begin 加一次修改为 362.4 ns。该探针仅测编辑，未包括提交。
四档规模中，Begin 均为零点查、零扫描、零克隆；
同键连续编辑一万次和一次命中读取合计一次点查、一次克隆，随后一次回退只增加一次点查。
空 Candidate 本体为 64 B。百万条 HashMap 下 1、10、100、1000 条增量的每份 PSS 增幅中位数约
498、1019、6198、87045 B，包含分配器及索引。固定 Running 的估计值为 34833 KiB。

- [设计与公共接口](RS-T23-design.md)
- [完整性能表和范围](RS-T23-performance-report.md)
- [V1–V40 和双模式稳定性](RS-T23-verification.md)
- [限制和后续边界](RS-T23-known-limitations.md)
- [原始证据](evidence/RS-T23/)

## 验证过程

[首次代码 Run](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52660582192) 两个架构均在 verify.sh 失败。
发现历史检查依赖旧 doctest 的路径和行号，原声明位置使 config/mod.rs 的 25、49 行变成 26、50 行。
140e5ad 仅将模块声明移至文件末尾，保留原有测试标识和验收脚本。
本机性能与稳定性测试使用首次代码版本的二进制，对应 tables.rs 和测试代码与修正后完全相同。
排查期间短暂启动的本地工作区检查与长测重叠，已停止，未与性能采样重叠。
正式工作区、真实组网和 Startup 验证以修正后的原生 CI 为准。

## 结论

**READY，待正式架构审核。** V1～V40 全部通过，代码 CI 为 [52661404781](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52661404781)。
CurrentThread 和 MultiThread 各运行 600 秒，共创建并取消 1,428,408,576 个 Candidate，
执行 4,285,225,728 次有效编辑。结束时两个 Runtime 均无存活任务，未观察到持续性资源增长。
本机另行验证 M2 组网和 Startup 回放。具备进入 RS-T24 的技术前提，须先完成正式架构审核。
分支未合入 main，未开始 RS-T24。
