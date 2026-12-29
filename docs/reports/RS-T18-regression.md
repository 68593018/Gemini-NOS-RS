# RS-T18 回归记录

验证以 main 的 b1b9607 为起点。旧版在独立 Git worktree 构建并跑完 102 项。新版本逐项比较名称和出现次数，覆盖默认、全 Feature 的 Debug、Release 四组。原有两个特殊环境测试继续标记 ignored，另行运行。普通测试数包括文档测试，未将重复构建、特殊运行和 Linux 场景累计进 102。

## 测试迁移

|原测试前缀|新包与前缀|通过项|
|---|---|---:|
|interface::tests|nos-model-interface / tests|2|
|route::tests|nos-model-route / tests|2|
|forwarding::tests|nos-model-forwarding / tests|1|
|interface::reconcile::tests|nos-interface / reconcile::tests|2|
|route::select::tests|nos-route / select::tests|3|
|forwarding::kernel::tests|nos-forwarding / kernel::tests|2|
|route::forwarding_tests|nos-forwarding / lifecycle|1|
|其他同名测试|原名|89|

[测试逐项映射](evidence/RS-T18/test-map.log)与[新旧日志](evidence/RS-T18/)可交叉核对。kernel_lifecycle 同样从 route::forwarding_tests 移至 lifecycle，仍通过 forwarding-probe.sh 在隔离网络命名空间执行。独立 single_writer_four_readers 沿用 NOS_BENCH_MODE。测试夹具从生产 Model 的可选模块移至 Router 测试目录。

## 覆盖与证据

- [verify.sh 输出](evidence/RS-T18/verify.log)包括 fmt、Clippy、Data Core、Config、所有业务、产品、文档及 Management 各域测试。
- [Linux](evidence/RS-T18/linux.log)、[Interface](evidence/RS-T18/interface.log)、[Route](evidence/RS-T18/route.log)、[Forwarding](evidence/RS-T18/forwarding.log) 与 [Management](evidence/RS-T18/management.log) 使用原 functional 脚本。独立检查脚本验证内核、所有权、CLI、交互与资源断言。
- [Startup](evidence/RS-T18/startup.log)跨版本读取，[Router](evidence/RS-T18/router.log)覆盖候选、提交、回退、保存、重启、损坏与冲突。[三路由器两主机](evidence/RS-T18/topology.log)覆盖双向 ICMP、TCP、UDP、下一跳变更、路由增删、重启与外部路由保留。
- runtime_lab.py smoke 分别运行 current、1、2、4、auto。状态和资源数据见 runtime-*.log 及[性能报告](RS-T18-performance-report.md)。
- [源码检查](evidence/RS-T18/compare-source.py)逐文件剔除导入和列明的模块声明、测试注入，统一类型路径后比较。Platform、Contract 使用 git diff 精确比较，生命周期测试从等待函数起比较全部测试体。[结果](evidence/RS-T18/algorithm.log)与 Git 差异结合审核，未发现业务逻辑变化。

## CI 排查

首次运行 52548103326 的验证脚本失败。公开 API 可见失败步骤，下载作业日志返回 HTTP 403。本地用真实日志重放定位到 Cargo 将测试程序放在 build/.../out 下，初版映射只匹配 deps，导致 13 项已通过测试未能对应历史名称。2fc5fc8 改为识别可执行文件名，并在原历史断言之上新增 RS-T16 的 102 项检查。未删减测试或改变业务断言。
