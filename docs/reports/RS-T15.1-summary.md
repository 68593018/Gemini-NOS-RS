# RS-T15.1 多线程、多核 Runtime

**CONDITIONAL READY，提交架构审核。RS-T16 未启动。**

[V1～V24](RS-T15.1-verification.md) 的技术与交付检查通过。仍需架构方核对 [路线图](../development/roadmap.md) 中 RS-ADJ-22～27 的逐号对应关系。任务与仓库仅明确给出 RS-ADJ-21 的正式内容，其他方向按本次边界归类，未代拟正式裁决。保留多 Storage、Network 业务域拆分、声明式 CLI、盒式优先和框式扩展。

- [设计](RS-T15.1-design.md) 保留单线程默认值，由 Product 创建唯一 Tokio Runtime。多线程用 `--runtime multi --workers 2`，也支持 1、4 或 auto。
- [V35](RS-T15.1-root-cause.md) 在旧版复现 24/100。Join 完成与调度器释放之间存在窗口。新版本在销毁前检查真实计数，真实未完成任务会使检查失败。
- [性能](RS-T15.1-performance-report.md) 两次确认真实 FIB 查询跨核重叠，最长分别约 0.796 和 3.422 ms。双 Worker 改善大表多会话吞吐，单前缀混合收敛更慢。四物理核并行 NOT VERIFIED。
- [稳定性](RS-T15.1-stability-report.md) 五模式合计 500 轮均无最终残留。两个同时运行的独立拓扑各超过 1800 秒。
- [原始证据](evidence/RS-T15.1/) 含 [校验清单](evidence/RS-T15.1/SHA256SUMS)、双架构 CI 步骤、两个失败预跑及复测。归档保留命令原始输出，包括 ip 输出行尾空格。

## Git 记录

基线 [da5a10e](https://github.com/68593018/Gemini-NOS-RS/commit/da5a10e4a31749ea792a6e7b0c0fcc0c2e801923)。[8bf8ca0](https://github.com/68593018/Gemini-NOS-RS/commit/8bf8ca0bf98f40cfb55c18025a13db754e8be399) 实现与 CI 冒烟，[91f5c2a](https://github.com/68593018/Gemini-NOS-RS/commit/91f5c2ae41ea39d61b53682c815157b14dba7653) 复跑与统计，[19a7d78](https://github.com/68593018/Gemini-NOS-RS/commit/19a7d789f6a31bc9f42e11073959d3702e6e148f) Data Core 实测和证据校验，[eea27ad](https://github.com/68593018/Gemini-NOS-RS/commit/eea27ad0df75dea5cd48c011ad063ed4876c9a42) 原始数据。最后两次提交仅归档证据和文档，最终 SHA 及对应 CI 在提交后回执中提供。
