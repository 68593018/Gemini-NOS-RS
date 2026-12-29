# RS-T16 · M2 Minimum NOS 阶段验收

**CONDITIONAL READY。M2 具备有条件关闭的工程依据，建议架构审核接受已知限制后关闭。** 本轮未发现阻断最小 IPv4 转发闭环的功能缺陷。保留最终审核权，未启动 M3 或其他专项。

## 验收结果

[25 项检查](RS-T16-verification.md) 均在定义范围内通过。正式 nos-router 与 nos-cli 在三个路由器、两台主机的 Linux 网络命名空间中，完成从配置提交、接口生效、直连与静态选路、FIB 确认到 Linux 实际收发报文的验证。配置发布、路径确认和业务可达分别核对。

- [产品组网](evidence/RS-T16/topology.log) 初始三节点 RIB、FIB 和内核主表分别为 3 / 4 / 3 项。当前线程和双 Worker 两组都经 CLI 更换下一跳，保存后删除配置，再重启恢复。切换前后及重启后双向 Ping、TCP、UDP 内容验证通过。冲突的外部路径未被纳入已确认 FIB，停止后仍保留。
- [历史回归](evidence/RS-T16/verify.log) 默认和全特性的 Debug、Release 四种组合各通过 102 项。五种 Runtime 配置均跑完整 Product 功能测试。真实 Netlink 事件丢失与订阅溢出后恢复通过。
- [长稳复核](evidence/RS-T16/previous.log) 复用已校验的 T15.1 二进制与证据。500 次正常及竞争场景启停最终任务数均为零。多线程两轮各满 1800 秒。未重跑完整性能矩阵和长稳，未扩大样机结论。
- [工程基线](RS-T16-architecture-baseline.md) 六个成员 src 共 6468 物理行，按非空非独立行注释口径为 5838 行，含内联测试。自有 Rust 受检代码未出现 unsafe。锁定外部包版本共 44 个，两个 Linux 目标的产品普通与构建依赖各 40 个。

## 提请审核

1. 接受真实内核删除拒绝 **NOT VERIFIED** 的证据缺口。[真实安装拒绝](evidence/RS-T16/install-fault.log) 和外部冲突均已实测。历史 T15 V44 不转为通过。
2. 接受进程内资源所有权、异常退出需人工核实、精确删除后新增可能短暂断流等边界。本地路由统一建模、增量确认和安全 Replace 属于后续设计。
3. 接受共享双核、有限时长和当前性能限制。默认保留 CurrentThread，四物理核并行、x86_64 长稳、硬件线速和长期可靠性未获本轮证明。

详见[限制与建议退出条件](RS-T16-known-limitations.md)、[性能与稳定性基线](RS-T16-performance-baseline.md)、[RS-ADJ-21～27 裁决登记](RS-T16-architecture-decisions.md)及[路线图](../development/roadmap.md)。T15.1 的编号核对事项已补齐。盒式优先、框式可扩展、分布式暂缓，正式里程碑编号不变。

## 版本与证据索引

|项目|记录|
|---|---|
|审核起点|[03260dbc42f26794683c5327119b06af28661414](https://github.com/68593018/Gemini-NOS-RS/commit/03260dbc42f26794683c5327119b06af28661414)，[CI 52478468815](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52478468815)，T15.1 已有条件关闭|
|T16 验收脚本与 CI|[387e98a](https://github.com/68593018/Gemini-NOS-RS/commit/387e98a83d37384d858b59269b045b1beceec1b5)，[CI 52480049168](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52480049168) 双架构通过，新增真实路径验证，原有步骤保留|
|证据归档|[b9dfe3a](https://github.com/68593018/Gemini-NOS-RS/commit/b9dfe3a307bdd722b057b7d21859812a5b523b1b)，[原始目录](evidence/RS-T16/)、[SHA256SUMS](evidence/RS-T16/SHA256SUMS)、[依赖清单](evidence/RS-T16/dependencies.csv)、[代码统计](evidence/RS-T16/files.csv)|
|最终报告提交|仅文档和路线图。最终 SHA 及运行链接随交付回执提供，在 [main 验证历史](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml?query=branch%3Amain) 按 SHA 查找对应的两份验证工件|

本轮未修改 crates、products、tools、Cargo.toml 或 Cargo.lock。历史报告保留原结论，后续裁决以本次登记为准。
