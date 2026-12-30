# RS-T27 真实业务配置迁移交付摘要

Interface 和 Static Route 已共用 Config Center。会话按键编辑，跨表提交只生成一个配置版本。回滚也通过订阅驱动业务。提交成功后需要独立核实接口、RIB、FIB 和内核状态。升级前须将 Format 1 离线转换为 Format 2。

建议裁定 **CONDITIONAL READY**，提交架构审核。单键事务、业务恢复和兼容性见验收矩阵。百万档恢复时间增加，显式保存及 Resync 会阻塞写者，万路由启动至 FIB 就绪时间也有增加。建议审核时确认产品规模下的延迟预算，详见专项汇总。

## 审核入口

|问题|依据|
|---|---|
|谁注册、校验及写入配置|[业务设计](RS-T27-design.md)、[架构](../architecture/config/config-center.md)|
|旧聚合对象和测试怎样退出|[迁移映射](RS-T27-migration-report.md)|
|如何保留旧文件并验证冷启动|[转换报告](RS-T27-startup-migration-report.md)、[产品操作](../user-guide/config-center.md#rs-t27-路由产品)|
|单键成本、内存、业务时延如何变化|[性能报告](RS-T27-performance-report.md)|
|如何核实长稳、组网、恢复与故障|[可靠性](RS-T27-reliability-report.md)、[限制](RS-T27-known-limitations.md)|
|逐项验收与专项回顾|[V1 至 V60](RS-T27-verification.md)、[RS-T23 至 RS-T27](RS-T27-config-center-final-report.md)|

## 提交与复核

已审核的 rs-t26 由 6825b00 快进 main 至 4bd5b07，保留 [T26 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52695915869) 及 [main CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52706156443) 回执。649a0ee 先存迁移前基线。3d0b680、3ac1781 迁移生产实现和夹具，b926785、9606436 补充测试及判据。

正式主测构建使用 9606436，保留 [CI 回执](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52712102416)。2b3df80 仅修正 MTU 诊断的汇总窗口。归档 final.json 对应[提交 2b3df80 的双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52723950655)。V59 对比源码、构建清单、工作流及脚本。归档本身会产生新提交，其两项原生 CI 必须再按完整 SHA 核对，见分支交付回执。

在仓库根目录解包到空目录，重算矩阵和性能表。原始日志中的 initial、smoke 和 pre 包含开发中断、失败及诊断材料，不用作通过凭据。

```bash
e=docs/reports/evidence/RS-T27
out=$(mktemp -d)
(cd "$e" && sha256sum -c SHA256SUMS)
tar xzf "$e/baseline.tar.gz" -C "$out"
tar xzf "$e/acceptance.tar.gz" -C "$out"
scripts/t27.sh verify "$out" > "$out/matrix.md"
diff -u docs/reports/RS-T27-verification.md "$out/matrix.md"
python3 tools/t27/report.py "$out" > "$out/performance.md"
cmp "$e/summary.csv" "$out/summary.csv"
python3 "$out/reliability.py"
```

全量复测需双核 ARM64 Linux、Rust 工具链、免交互 sudo 和独立网络命名空间。使用 scripts/t27.sh 的 baseline、build、check、topology、soak、legacy-soak、regression、trace-build、perf、trace、pair、legacy-perf 依次执行。先结束所有长稳和并行编译再计时。ci 子命令接收输出目录、运行 ID 和实际提交 SHA。merge.log 是批准快进时的一次性记录，复核时从基线解包保留，禁止为重建此记录移动 main。

交付分支为 rs-t27，等待正式架构审核。未将本阶段合入 main，未关闭专项，未启动 RS-T28。
