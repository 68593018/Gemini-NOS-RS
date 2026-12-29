# RS-T18 验收矩阵

[机器可读矩阵](evidence/RS-T18/matrix.csv) · [自动复核](evidence/RS-T18/validate.py) · [校验和](evidence/RS-T18/SHA256SUMS)

基线 b1b9607533990d139d96be11f864a15f2836ad94。正式源码、脚本和工作流以 2fc5fc81aa2b6d1eefceec0128c4df118a9eb3e6 为核对点。V3～V17 的独立编译记录统一见 [selections.log](evidence/RS-T18/selections.log)。矩阵按本任务的功能回归与代表性测量判定，未重跑完整 M2 性能专项。

|编号|验证|结果|证据|
|---|---|---|---|
|V1|GitHub main、RS-T17、原型 CI|PASS|[baseline.log](evidence/RS-T18/baseline.log) · [t17.json](evidence/RS-T18/t17.json)|
|V2|目录及 10 个成员|PASS|[inventory.log](evidence/RS-T18/inventory.log) · [after/meta.json](evidence/RS-T18/after/meta.json)|
|V3|Contract 独立构建|PASS|[after/contract.tree](evidence/RS-T18/after/contract.tree)|
|V4|Platform 默认和 Linux Access|PASS|[after/platform.tree](evidence/RS-T18/after/platform.tree) · [after/platform-linux-access.tree](evidence/RS-T18/after/platform-linux-access.tree)|
|V5|Interface Model 独立构建|PASS|[after/model-interface.tree](evidence/RS-T18/after/model-interface.tree)|
|V6|Route Model 独立构建|PASS|[after/model-route.tree](evidence/RS-T18/after/model-route.tree)|
|V7|Forwarding Model 独立构建|PASS|[after/model-forwarding.tree](evidence/RS-T18/after/model-forwarding.tree)|
|V8|Interface 独立构建|PASS|[after/interface.tree](evidence/RS-T18/after/interface.tree)|
|V9|Route 独立构建及非 Linux 编译|PASS|[after/route.tree](evidence/RS-T18/after/route.tree) · [route-wasi.log](evidence/RS-T18/route-wasi.log)|
|V10|Forwarding 构建|PASS|[after/forwarding.tree](evidence/RS-T18/after/forwarding.tree)|
|V11|Model 仅向下依赖|PASS|[boundaries.log](evidence/RS-T18/boundaries.log)|
|V12|Platform 无业务或 Model 依赖|PASS|[boundaries.log](evidence/RS-T18/boundaries.log)|
|V13|成员边符合无环方向、Cargo 解析成功|PASS|[after/meta.json](evidence/RS-T18/after/meta.json) · [boundaries.log](evidence/RS-T18/boundaries.log)|
|V14|16 组实际闭包与编译|PASS|[selections.log](evidence/RS-T18/selections.log)|
|V15|独立 CLI Client|PASS|[after/management-client.tree](evidence/RS-T18/after/management-client.tree)|
|V16|Management 按域选配 Query|PASS|[after/management-server.tree](evidence/RS-T18/after/management-server.tree) · [selections.log](evidence/RS-T18/selections.log)|
|V17|完整 Router|PASS|[after/router.tree](evidence/RS-T18/after/router.tree) · [after/router.features](evidence/RS-T18/after/router.features)|
|V18|Debug、Release 默认和全特性|PASS|[verify.log](evidence/RS-T18/verify.log)|
|V19|fmt、Clippy 严格模式|PASS|[verify.log](evidence/RS-T18/verify.log)|
|V20|锁文件第三方条目一致、无 unsafe|PASS|[inventory.log](evidence/RS-T18/inventory.log)|
|V21|Data Core 全部基线用例|PASS|[verify.log](evidence/RS-T18/verify.log) · [runtime-data.log](evidence/RS-T18/runtime-data.log)|
|V22|Config 基线及持久化用例|PASS|[verify.log](evidence/RS-T18/verify.log) · [router.log](evidence/RS-T18/router.log)|
|V23|Interface 回归|PASS|[interface.log](evidence/RS-T18/interface.log) · [verify.log](evidence/RS-T18/verify.log)|
|V24|Route 回归|PASS|[route.log](evidence/RS-T18/route.log) · [verify.log](evidence/RS-T18/verify.log)|
|V25|Forwarding 回归及隔离内核测试|PASS|[forwarding.log](evidence/RS-T18/forwarding.log) · [check-forwarding.log](evidence/RS-T18/check-forwarding.log)|
|V26|Management CLI 回归|PASS|[management.log](evidence/RS-T18/management.log) · [check-management.log](evidence/RS-T18/check-management.log)|
|V27|RS-T16 Startup 加载|PASS|[startup.bin](evidence/RS-T18/startup.bin) · [startup.log](evidence/RS-T18/startup.log)|
|V28|Commit、Rollback、Save、Restart|PASS|[router.log](evidence/RS-T18/router.log)|
|V29|三路由器两主机拓扑|PASS|[topology.log](evidence/RS-T18/topology.log)|
|V30|双向 IPv4 Ping|PASS|[topology.log](evidence/RS-T18/topology.log)|
|V31|双向 TCP、UDP|PASS|[topology.log](evidence/RS-T18/topology.log)|
|V32|静态路由增删、链路恢复|PASS|[router.log](evidence/RS-T18/router.log) · [forwarding.log](evidence/RS-T18/forwarding.log)|
|V33|外部路由冲突及退出后保留|PASS|[topology.log](evidence/RS-T18/topology.log)|
|V34|五种 Runtime|PASS|[runtime-current.log](evidence/RS-T18/runtime-current.log) · [runtime-1.log](evidence/RS-T18/runtime-1.log) · [runtime-2.log](evidence/RS-T18/runtime-2.log) · [runtime-4.log](evidence/RS-T18/runtime-4.log) · [runtime-auto.log](evidence/RS-T18/runtime-auto.log)|
|V35|current 和 multi-2 各 50 次启停|PASS|[cycles-idle.log](evidence/RS-T18/cycles-idle.log)|
|V36|同机交替测量与复测|PASS|[medians.log](evidence/RS-T18/medians.log) · [repeat.log](evidence/RS-T18/repeat.log)|
|V37|ARM64 完整 CI|PASS|[ci-52548759894.json](evidence/RS-T18/ci-52548759894.json)|
|V38|x86_64 完整 CI|PASS|[ci-52548759894.json](evidence/RS-T18/ci-52548759894.json)|
|V39|核心算法与 102 项名称核对|PASS|[algorithm.log](evidence/RS-T18/algorithm.log) · [test-map.log](evidence/RS-T18/test-map.log)|
|V40|七份报告、目录、依赖图、路线与证据索引|PASS|[validation.log](evidence/RS-T18/validation.log) · [SHA256SUMS](evidence/RS-T18/SHA256SUMS)|

## 复核方法

在仓库根执行以下命令。源代码审计需要可读取 main 基线的 Git 历史。验证命令只读取已归档结果，重新运行构建和命名空间测试的步骤见[回归报告](RS-T18-regression.md)及 .github/workflows/verify.yml。

```bash
E=docs/reports/evidence/RS-T18
(cd "$E" && sha256sum -c SHA256SUMS)
python3 "$E/validate.py"
python3 "$E/test-map.py"
python3 "$E/compare-source.py"
python3 "$E/medians.py"
```
