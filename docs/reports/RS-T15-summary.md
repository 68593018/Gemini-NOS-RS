# RS-T15 综合性能及稳定性验证

**NOT READY，等待架构审核。** 48 项 PASS、V35 FAIL、V44 NOT VERIFIED。该裁决针对本次验收，不建议切换产品 Runtime。未启动 RS-T16。

[逐项裁决及测试计数](RS-T15-verification.md) · [性能报告](RS-T15-performance-report.md) · [Runtime](RS-T15-runtime-comparison.md) · [长稳](RS-T15-stability-report.md) · [问题与建议](RS-T15-bottleneck-analysis.md) · [CSV](evidence/RS-T15/summary.csv) · [原始数据](evidence/RS-T15/)

## 结论

- 原生 ARM64 双核，正式 Release nos-router 与 nos-cli。100 与 10000 条附加静态路由两轮长稳分别 1800.63、1800.25 秒，各 1800 个循环，未见持续等速内存增长。万条轮记录真实丢失和订阅溢出，采样时已恢复。不能外推长期无泄漏。
- 单线程万条 Startup 首次完整确认中位 271.39 ms，监听 6.78 ms。空配置至万条的 PSS 约 2.27 到 16.85 MiB。12 个小表实例合计 168 FD、12 个 OS 线程，不能据此声称大规模仿真容量。
- 10 万项四读者写入 T8 相对 T7 本轮下降约 2.1%，百万项下降约 28%，但百万项仅 7/12 对变慢，背景负载和调度长尾明显。历史 13.6%、1.9% 和 P99.9 差值均未稳定复现，保留风险。
- 千接口的全量 Dump、十万静态乘千直连的下一跳解析、万条表小变更时的全量回读和 CLI 同步工作值得后续审核。正式产品万条全量装撤有效速率约 3.77 万和 4.36 万条/s。五万与十万只属隔离模块。
- 四个持续管理客户端使单线程 No Shutdown 恢复中位从 277 增至 801 ms，双 Worker 在压力下为 1058 ms。多线程停机剩余 Task 非零，独立多实例重复试验也复现。进程、Socket、路由及命名空间均已清理，不能据此豁免断言。
- 三路由器 Linux veth 路径 TCP 单流空载 16.86 Gbit/s，持续 CLI 时 12.47 Gbit/s。UDP 500 Mbit/s 对应收端丢包中位 4.95% 和 10.79%。这是共用双核的短时软件转发测量，非端口能力。
- 安装失败 Kernel(NetworkUnreachable, 101) 与外部 Conflict 已由正式 CLI 验证。保持所有权前提的真实撤回拒绝仍无法可靠构造。

## Git、范围与证据解释

基线 [365667d](https://github.com/68593018/Gemini-NOS-RS/commit/365667dd0b3f24c35bda4a9198f355e7520f56f2)，主测工具 [bc9a0c4](https://github.com/68593018/Gemini-NOS-RS/commit/bc9a0c4f37c8e8e044e1f2f910c8e1f23cecdd2e)，加强丢失恢复判据和 Socket 核对 [c47b4cf](https://github.com/68593018/Gemini-NOS-RS/commit/c47b4cf)，单独中断计时和线程 CPU [e4f3a41](https://github.com/68593018/Gemini-NOS-RS/commit/e4f3a41bb3ffded558257c00f133c4740f8c35d0)。仅改 CI、测试脚本和 tools/route-scale.rs，新增报告和证据。无产品源码、Crate、Cargo 依赖或默认架构变化。CI 见[主测提交](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52459119402)、[工具定版](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52467761359)和[main 检查历史](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml?query=branch%3Amain)。CI 冒烟通过不代表扩展组通过。

1. [主批次](evidence/RS-T15/run.log)的接口组在 Lost 时遇到空表，首跑作废。脚本迭代期间修改了正在执行的 shell 文件，导致生命周期组结束后 shell 解析出错，原始输出已保留。未将此批次标记为全通过。[整组复跑](evidence/RS-T15/interface-retest.log)要求 Ready、完整表和预期内容。[预跑](evidence/RS-T15/pilot/)及 runtime-pilot.log 不进入正式分位。启动 trace 中早期空版本的 dispatch_ns 和 rib_fib_ns 不用于恢复，最终工具已排除该段。
2. [长稳](evidence/RS-T15/PERF-11/soak.log)、[套接字](evidence/RS-T15/PERF-08/namespace.log)、[中断](evidence/RS-T15/PERF-09/outage.log)和[实例复测](evidence/RS-T15/instances-repeat.log)分项归档。运行 python3 -B scripts/perf_summary.py docs/reports/evidence/RS-T15 可重建 8310 条指标序列。命令会返回 1，因为含预热在内有 245 条未通过的实验停机断言，分别为 Runtime 5、命名空间补测 2、实例主测 116、实例复测 122。它们属于同类问题，不能当成 245 个独立缺陷。
3. [最终 quick](evidence/RS-T15/quick/run.log)完整执行八组，产生 932 条序列和[547 个历史比较键](evidence/RS-T15/quick/comparison.csv)。仅用于验证流程。完整回归基于不变的产品源码，见[按命令计数](evidence/RS-T15/regression/t15-counts.csv)。V50 的交付提交号与最终 CI 在提交后生成，随最终回执提供。
