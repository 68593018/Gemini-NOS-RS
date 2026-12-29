# RS-T17 验收报告与证据索引

[交付摘要](RS-T17-summary.md) · [逐项 V1～V37 判定](../../prototypes/rs-t17/evidence/matrix.md) · [生产回归](RS-T17-regression.md)

## 版本与 CI

**V1～V37 全部通过。** V37 的两架构生产完整性、工作区测试、生命周期、离线装配、M0～M2 完整回归及工件上传步骤均成功。

本轮验收源码为 [e4ca8f80281dd0e7094e8550a5f4d3b2ab834808](https://github.com/68593018/Gemini-NOS-RS/commit/e4ca8f80281dd0e7094e8550a5f4d3b2ab834808)。[本轮运行 52541814853](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52541814853)覆盖原型和生产回归。

|原生架构|GitHub job|结果|
|---|---|---|
|ARM64|[162561301680](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52541814853/job/162561301680)|PASS|
|x86_64|[162561302368](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52541814853/job/162561302368)|PASS|

## 证据索引

|验收项|说明及原始记录|
|---|---|
|V1～V2|[基线与 RS-T16](../../prototypes/rs-t17/evidence/baseline.log)、[工具链与工作区](../../prototypes/rs-t17/evidence/workspace.log)、[源码摘要](../../prototypes/rs-t17/evidence/sources.sha256)|
|V3～V15|[装配报告](RS-T17-assembly-report.md)、[Cargo 命令、编译事件、预期失败与生成代码](../../prototypes/rs-t17/evidence/build.log)|
|V16～V29|[数据访问报告](RS-T17-data-access-report.md)、[集成测试](../../prototypes/rs-t17/platform/tests/public.rs)、[编译反例](../../prototypes/rs-t17/platform/src/data.rs)、[测试输出](../../prototypes/rs-t17/evidence/workspace.log)|
|V30～V34|[启动、信号及退出](../../prototypes/rs-t17/evidence/process.jsonl)、[超时、异常及强杀](../../prototypes/rs-t17/evidence/stop.jsonl)、[多核](../../prototypes/rs-t17/evidence/parallel.log)|
|V35|[性能报告及原始样本链接](RS-T17-performance-report.md)、[性能命令结果](../../prototypes/rs-t17/evidence/performance.log)、[同内核采样](../../prototypes/rs-t17/evidence/bench.log)|
|V36|[持续试验](../../prototypes/rs-t17/evidence/soak.jsonl)、[资源统计](../../prototypes/rs-t17/evidence/summary.log)|
|V37|[本机回归](../../prototypes/rs-t17/evidence/regression.log)、[两架构 job 与步骤](../../prototypes/rs-t17/evidence/ci.json)、[CI 工作流](../../.github/workflows/rs-t17.yml)|

[原型目录](../../prototypes/rs-t17/README.md)说明完整复现方式。本轮复用原始数据，仅用 verify.py 的 --report 汇总并核对 CI。旧版 docs/reports/evidence/RS-T17 及[先前报告](https://github.com/68593018/Gemini-NOS-RS/tree/483bc3d79d453bf8747ea25f5cb4f1b48f6e7dd7/docs/reports)保留作历史参考，与本轮证据分开。

在仓库根目录运行以下只读检查。报告归档提交的 HEAD 和对应 CI 可由最后两行定位，归档提交自身的运行 ID 由最终交付回执列出。

```bash
git fetch origin rs-t17
git diff --exit-code origin/rs-t17 HEAD
cd prototypes/rs-t17
sha256sum -c evidence/sources.sha256
(cd evidence && sha256sum -c SHA256SUMS)
git rev-parse HEAD
curl -fsSL "https://api.github.com/repos/68593018/Gemini-NOS-RS/actions/runs?head_sha=$(git rev-parse HEAD)"
```
