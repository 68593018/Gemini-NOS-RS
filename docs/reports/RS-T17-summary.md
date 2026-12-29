# RS-T17 产品自动装配及公共数据访问机制原型交付

**CONDITIONAL READY，提交 GitHub 实仓架构审核。** V1～V37 实测 37 PASS、0 FAIL、0 NOT VERIFIED。小表公共读取成本、不可抢占的阻塞操作以及限定的装配布局仍是采用条件。未合入 main，未启动后续专项。

|版本|记录|
|---|---|
|main 基线|[b1b9607533990d139d96be11f864a15f2836ad94](https://github.com/68593018/Gemini-NOS-RS/commit/b1b9607533990d139d96be11f864a15f2836ad94)|
|已有 rs-t17 起点|483bc3d79d453bf8747ea25f5cb4f1b48f6e7dd7|
|本次源码与自动验收|[e4ca8f80281dd0e7094e8550a5f4d3b2ab834808](https://github.com/68593018/Gemini-NOS-RS/commit/e4ca8f80281dd0e7094e8550a5f4d3b2ab834808)|
|验收|[V1～V37 矩阵](../../prototypes/rs-t17/evidence/matrix.md) · [CI 及证据索引](RS-T17-verification.md)|

## 审核要点

[六项架构方向](RS-T17-architecture-decisions.md)分别记录实测范围和限制。Cargo 直接依赖选配 Edge、Full，Rust nos-build 生成强类型装配。数据所有者保留唯一写权，可信实例内开放读与订阅，Prepare 拒绝缺表、类型和能力错配。启动与业务收敛分开，资源依赖决定停止次序。

- [装配与生命周期](RS-T17-assembly-report.md)覆盖离线构建、Alias、Feature、条件依赖、ThinLTO 及 14 次故障注入。两次阻塞负例由外部强杀，未计作正常清理。
- [数据访问](RS-T17-data-access-report.md)覆盖不可 Clone 的借用、两种 Storage、删除游标后继续分页、溢出及重同步。Prefix 仅验证能力接口。公共订阅实现只对照了 M1 的单次写入子集。
- [性能与稳定性](RS-T17-performance-report.md)记录 400 次常规启停、双模式各 600 秒和约 1.915 核并行。与生产直接泛型读取相比，1K 等效吞吐下降 14.43%～15.59%，10K 下降 12.34%～12.87%。本轮未优化。
- [回归与完整性](RS-T17-regression.md)覆盖生产 M0～M2，生产 Rust 源码、清单、锁文件、产品及脚本保持基线内容。新增代码集中于独立原型，CI 使用分支专用工作流。

归档提交只更新文档和验收记录。可通过[验收索引](RS-T17-verification.md)核对源码校验和、归档 SHA 和该 SHA 触发的双架构任务。
