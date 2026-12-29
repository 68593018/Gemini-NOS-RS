# RS-T18 交付摘要

**READY，提交正式架构审核。** 本次只拆分工程与适配接口。未合入 main，未启动 RS-T19。未发现业务算法或运行行为变化，无需新增架构裁决。

## 版本与范围

|对象|版本与结果|
|---|---|
|GitHub 实仓|[68593018/Gemini-NOS-RS](https://github.com/68593018/Gemini-NOS-RS)|
|main|b1b9607533990d139d96be11f864a15f2836ad94，创建分支前与指定版本相同|
|RS-T17|e653d896997b6a36e86ce02c6fb2d4f67d3c6877，[52543138296](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52543138296) 成功|
|独立原型和证据|f3abc219eae1226dc17f55b7df3b913bba965c56，仅恢复原型、报告和证据，未合并原型分支|
|拆分实现|90800c45be019718786faf5a4f142d5157099b0f|
|最终源码与验证脚本|2fc5fc81aa2b6d1eefceec0128c4df118a9eb3e6|
|双架构 CI|[52548759894](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52548759894)，[ARM64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52548759894/job/162585245530) 与 [x86_64](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52548759894/job/162585246062) 全部成功|
|rs-t18 交付提交|[本报告首次入库的提交](https://github.com/68593018/Gemini-NOS-RS/commits/rs-t18/docs/reports/RS-T18-summary.md)，仅含文档与验证证据。可用下方命令取完整 SHA|

```bash
git log -1 --format=%H --diff-filter=A rs-t18 -- docs/reports/RS-T18-summary.md
```

Git 提交哈希包含报告自身内容。最终推送 SHA 和该提交的运行编号随交付回执提供。[归档 CI 作业](evidence/RS-T18/ci-52548759894.json)与[制品摘要](evidence/RS-T18/artifacts.json)对应上表的最终源码。初次运行的失败与修复见[回归报告](RS-T18-regression.md)。

## 审核重点

- [工程结构与统计](RS-T18-crate-structure.md)列出 6 → 10 个成员。移除 nos-network、nos-model，替换为 Interface、Route、Forwarding 的三个实现包和三个模型包。nos-cli 入口保持原样。
- [新旧依赖图](RS-T18-dependency-report.md)及 16 组编译证明未选择的业务按需裁剪。Platform 与 Contract 无源码变化。第三方锁定条目 44 → 44，无 unsafe。
- [模型迁移](RS-T18-model-migration.md)记录 Running 暂由 Management 服务端承载。RS-T23～RS-T27 继续负责配置演进，RS-T33 移除 Management 到各业务 Query 的依赖，RS-T35 再处理装配。当前 Router 保持显式装配和单 Runtime。
- [回归](RS-T18-regression.md)覆盖 M0～M2 全部 102 项、旧版 Startup、命名空间拓扑与五种 Runtime。[V1～V40](RS-T18-verification.md)逐项链接原始证据。
- [性能与资源](RS-T18-performance-report.md)只覆盖代表性场景。10K FIB 启动确认中位数 257.31 → 269.28 ms，RSS 19336 → 19292 KiB。两版各完成 current 和 multi-2 各 50 次启停。小样本和短时波动限制性能结论，原 M2 已知限制继续有效。
