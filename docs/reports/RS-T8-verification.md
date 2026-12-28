# RS-T8 验证矩阵

重构前后分别使用 `b9be2b0` 与 `0bd9856`。[原脚本日志](evidence/RS-T8/before.log) · [扩展脚本日志](evidence/RS-T8/after.log) · [双架构原始作业](evidence/RS-T8/ci.json)。本地 Linux aarch64，GitHub 两个 Ubuntu 24.04 原生 runner 均执行 scripts/verify.sh。结果按实际检查类型列出。性能复测只在本地执行。

|编号|验收内容|结果与证据|
|---|---|---|
|V1|本地和远端基线|通过。[起点](evidence/RS-T8/baseline.log)中 HEAD、origin/main、FETCH_HEAD 和远端 main 均为 b9be2b0，工作区干净|
|V2|重构前回归|通过。[before.log](evidence/RS-T8/before.log) 原七步全部成功，11 单元、47 集成、18 文档|
|V3|六成员 Workspace|通过。[Metadata](evidence/RS-T8/dependencies.log) 逐个验证五库一二进制|
|V4|独立构建|通过。[builds.log](evidence/RS-T8/builds.log) 对六成员逐个 cargo build --release --locked -p，列出库及二进制大小|
|V5|Contract 依赖|通过。Metadata 和 [cargo tree](evidence/RS-T8/builds.log) 均显示无依赖|
|V6|TableSpec|通过。[源码断言](evidence/RS-T8/audit.log) 逐字核对文档、关联类型和 NAME|
|V7|Validate|通过。同一断言核对关联错误和方法，产品测试检查原始错误值|
|V8|原路径兼容|通过。[差异](evidence/RS-T8/migration.log) 只替换两处定义，原测试和 tools 源码未改，均可编译|
|V9|Trait 同一性|通过。legacy_and_contract_paths_are_interchangeable 编译验证任意实现者的双向约束|
|V10|Model 不依赖 Platform|通过。[全特性 Model 树](evidence/RS-T8/builds.log) 只指向 Contract|
|V11|Model 与 Platform 集成|通过。[产品侧测试](../../products/router/tests/model.rs) 验证拒绝无效候选、旧值保留与强类型入表|
|V12|Network / Management 边界|通过。[计数和源码](evidence/RS-T8/audit.log) 均为零代码行，只有职责注释|
|V13|Router 运行|通过。[命令输出](evidence/RS-T8/builds.log) 为 nos-router 0.1.0，router_prints_identity_and_exits 断言输出及正常退出|
|V14|依赖方向自动检查|通过。[正例与反例](evidence/RS-T8/dependencies.log) 中真实图通过，临时 Model → Platform 测试边被拒|
|V15|原 76 项完整回归|通过。[测试名与次数比对](evidence/RS-T8/audit.log) 在 Debug 和 Release 均无缺项。按重数比对，忽略文档源码行号迁移|
|V16|新增测试|通过。Trait 双向兼容、Model 集成、Router 输出三项，合计 79 项。重复运行的文档测试不另计|
|V17|历史工具|通过。[冒烟](evidence/RS-T8/builds.log) 执行 data-bench、core-soak，另有 core-bench 与 subscription-bench 配对及 [021389c 兼容验证](evidence/RS-T8/legacy/run.log)|
|V18|代表性性能对照|已执行，有保留。[首轮及交替复测](RS-T8-migration-report.md)覆盖全部六类，四读者并发写有未完全解释的下降|
|V19|ARM64 Release 与测试|通过。[原生 ARM64 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52405776730/job/162105230898) 和本地 after.log|
|V20|x86_64 Release 与测试|通过。[原生 x86_64 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52405776730/job/162105231468)，含 cargo test --workspace --release --locked|
|V21|工程质量|通过。[after.log](evidence/RS-T8/after.log) 含 fmt、默认和全特性全目标 check/严格 Clippy、workspace 测试、单独 doc 测试、Release 构建测试及 rustdoc|
|V22|第三方依赖|通过。[锁文件全项核对](evidence/RS-T8/audit.log) 的 13 个外部条目完全相同|
|V23|架构与路线|通过。[总体架构](../architecture/software-architecture.md) 区分已实现和设计，[路线](../development/roadmap.md)列 T8～T16，保留 M3～M5|
|V24|禁止事项|通过。[代码提交清单与差异](evidence/RS-T8/migration.log) 及源文件审核确认未增加业务、运行时、平台算法、HAL、动态框架或新第三方包|
|V25|Git 交付|通过。实现已推送到 main 并触发 [52405776730](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52405776730)。最终报告归档的 SHA、CI 与工作区核对随归档后回执提供|

首次手工调用 data-bench 将容量误作并发读者数，触发线程资源限制，超时终止。[错误调用](evidence/RS-T8/smoke-invalid-args.log)不用于结论。按 scripts/data-bench.py 的五个参数以 `batch 100000 64 4 0` 重跑成功，记录 1,563 批、6,252 次登记和通知。core-soak 仅运行 3 秒检查兼容，未重新做长稳验收。无完整性能矩阵、跨架构性能等价或新增业务能力声明。
