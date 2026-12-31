# RS-T36 验收矩阵

验收对象是本期审计和交付，历史失败与未验证结论独立保留。证据名对应 [报告索引](RS-T36-summary.md) 和 [回归包](evidence/RS-T36/regression.tar.gz) 内 raw/。V29、V30、V32 由提交后同 SHA 回执终判，表内保留归档时点。

|编号|条件|方法|结果|证据|状态|
|---|---|---|---|---|---|
|V1|获批版本正确|核对分支及作业|4144e1c 双绿，39/0/1|[分支](evidence/RS-T36/rs-t35.json)|PASS|
|V2|快进无重写|核对父链与 main|73e5bf5→4144e1c|[审核](RS-T35-architecture-review.md)|PASS|
|V3|合入后双架构|匹配 push 与主线 SHA|52949612926 成功|[main](evidence/RS-T36/main.json)|PASS|
|V4|关闭并分支|查审核、Git 基点|T35 限制关闭，T36 同基点|[版本](RS-T36-version.md)|PASS|
|V5|任务及补充交付覆盖|检查祖先和原型分支|T0–35、6.x、15.1、R1/R2 列出|[追溯](RS-T36-task-traceability.md)|PASS|
|V6|历史正式结论全部可逐号核验|比原报告、后续审核|部分仅送审，CFG-L、T29-L 原文缺|[限制](RS-T36-known-limitations.md)|NOT VERIFIED|
|V7|原 AD 全项审计|逐号查代码与范围|01–20 区分方向与实现|[裁决](RS-T36-architecture-audit.md)|PASS|
|V8|确认 ADJ 全部落实|比正式原文与路径|22/23/24/27 部分，其他编号缺档，不能确认全部|[裁决](RS-T36-architecture-audit.md)|NOT VERIFIED|
|V9|总体与运行图|核对 product.rs|两图分清进程、线程、任务及数据流|[总设](../architecture/software-architecture.md)|PASS|
|V10|依赖边界|metadata、编译和反例|11 包，无发现逆向或环|workspace、edges、[版本](RS-T36-version.md)|PASS|
|V11|存储与句柄|对照 Storage 实现和测试|三生产后端，唯一写|[详细设计](../architecture/data/RS-T22-data-core.md)、history/nodes.log|PASS|
|V12|增量、溢出及分页示例|逐段比源|9 段业务代码|同 V11、extra/prefix|PASS|
|V13|三域与时序|比 drive、operation、prepare|八条路径及失步分支|[网络设计](../architecture/core-network.md)|PASS|
|V14|事务与持久化|核配置路径及恢复|版本、Save、Rollback 和冷启|[管理设计](../architecture/config/config-center.md)、public.log|PASS|
|V15|声明与扩展|比 COMMANDS、registry 和 point|提供别名完整变更|同 V14、extra/compat|PASS|
|V16|流式与弱一致|检查 pages 和超时|分页及终止路径与实测相符|pause、client、同 V14|PASS|
|V17|自主初始化|prepare 与启动失败测试|依赖等待和停止通过|assembly|PASS|
|V18|完整装配示例|比 T34 B 与现产品|沿用完整源码|[示例](RS-T34-assembly-design.md)|PASS|
|V19|业务开发指引|逐项对照接入步骤|15 步及 OSPF 边界|[指南](../development/development-guide.md)|PASS|
|V20|构建与运行|检查参数、域选择|固定产品，客户端单建|[产品指南](../user-guide/router.md)、features|PASS|
|V21|冻结性能|核 T35 表与 SHA256SUMS|20 个指标，沿用原场景|[基线](RS-T36-performance-baseline.md)|PASS|
|V22|容量分类|对照校验器、实测规模|接口 1024/实测1000，静态16384|[清单](RS-T36-product-capability.md)|PASS|
|V23|不重判历史|查原矩阵和限制|V32 FAIL、NV 保留|[清单](RS-T36-known-limitations.md)|PASS|
|V24|耐久证据复用|查两窗口和重启日志|各1800秒、合计100次|[T35](RS-T35-stability-report.md)|PASS|
|V25|完整回归入口|执行 t27 和 t34|21 项、16 树、8 域、39 输入|[回归](RS-T36-regression-report.md)|PASS|
|V26|业务及流式回放|差分、ACK、慢读|500/512/1000 批，FD 复原|extra、pause|PASS|
|V27|网络与资源|m2_accept、runtime_lab|双向三类流量、五模式和清理通过|history/topology.log、runtime 日志|PASS|
|V28|M4 差距分析|比较原 C/C++ 与现代码|九类、顺序和待审事项|[评估](RS-T36-m4-readiness.md)|PASS|
|V29|最终 ARM64 CI|查 ubuntu-24.04-arm|待同提交 Verify|[绑定规则](RS-T36-version.md)|NOT VERIFIED|
|V30|最终 x86_64 CI|查 ubuntu-24.04|待同提交 Verify|同 V29|NOT VERIFIED|
|V31|源码、锁及构建一致|比 Git 树与文件摘要|T34 B 至本次生产零变更|[散列](evidence/RS-T36/inputs.sha256)|PASS|
|V32|远端归档完整|对照分支 SHA 与校验单|本地校验完成，待推送回执|[校验](evidence/RS-T36/SHA256SUMS)|NOT VERIFIED|
