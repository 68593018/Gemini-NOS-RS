# RS-T17 产品自动装配与公共表原型

**结论为 CONDITIONAL READY。** 原型已能支持架构裁决。建议先批准限定范围的构建期装配和分阶段启动，按表评估公共 Reader。保留生产 Data Core 与显式绑定路径。

|交付项|记录|
|---|---|
|基线|main，b1b9607533990d139d96be11f864a15f2836ad94，开始时干净|
|分支和最终原型|rs-t17，[ca291afd75eb49d9c1f1c61454a59ce0ed3e589e](https://github.com/68593018/Gemini-NOS-RS/commit/ca291afd75eb49d9c1f1c61454a59ce0ed3e589e)|
|原型 CI|[52491001649](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52491001649)，ARM64 与 x86_64 全部步骤通过|
|归档|最终报告提交与其 CI 随交付回执列出，仓库中按[复现命令](RS-T17-verification.md)查询|
|本地|Linux ARM64 两核，Rust 1.101.0，Python 3.14.4。[运行二进制校验](evidence/RS-T17/final/revision.log)|

## 主要结果

- [产品装配](RS-T17-assembly-report.md) 在独立 Workspace 中实现。Full 自动调用 Interface、View、Route、Forwarding，Edge 只调用 Interface。测试覆盖关闭特性、别名修改、传递依赖、缺表、离线与 ThinLTO。两个产品 main 和 build 入口完全相同。
- Init 的异构返回值由局部变量持有。Prepare 在启动前暴露依赖错误。已启动任务按依赖逆序停止，四组各 100 次进程启停和六次故障注入通过。
- [公共数据](RS-T17-data-access-report.md) 保留 TableSpec 和唯一写权，复用生产订阅与重同步。实例、表类型和有序访问能力分别校验。普通读取无法直接获得有序遍历。
- [性能](RS-T17-performance-report.md) 中缓存后的精确读取配对中位倍率为 0.985～1.034。获取约 50～56 ns，增量通知配对中位开销约 6.8%～9.1%。两种 Runtime 均完成 600 秒混合验证。
- [M0～M2 回归](RS-T17-regression.md) 通过。生产源代码、依赖、脚本和二进制校验值保持不变。未合入 main，未启动 RS-T18。

## 审核要点

1. 是否接受 links、工作区布局和 Python 构建前提。若维护成本过高，允许退回宏加显式入口清单。
2. 是否采用 Init / Prepare / Start，同时要求明确依赖排序校验、任务就绪和停止期限。
3. 是否只对部分小型公共表试用目录。可信 Init 可以主动声明请求，未提供独立授权策略。既有 Reader 会延长表生命周期。大值克隆及逐次订阅分配仍有成本。

[四项裁决建议](RS-T17-architecture-decisions.md) · [V1～V37 矩阵及复现](RS-T17-verification.md) · [原型和脚本](../../prototypes/rs-t17/) · [原始证据](evidence/RS-T17/) · [校验清单](evidence/RS-T17/SHA256SUMS)
