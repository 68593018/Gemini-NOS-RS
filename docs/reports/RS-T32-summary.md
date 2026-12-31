# RS-T32 声明式 CLI 与平台诊断

**[正式裁决](RS-T32-architecture-review.md) CONDITIONAL READY，CLOSED WITH KNOWN LIMITATIONS。** 39 种历史输入均已迁移并在两版执行。四会话吞吐未见稳定超阈值退化。声明式检查增加了服务端固定耗时，10K 单会话长批复测执行中位数增加 0.40 µs。T31 V32 仍为 FAIL。已快进合入 main。

[审计](RS-T32-cli-audit.md) · [设计与两例](RS-T32-cli-design.md) · [逐条迁移](RS-T32-command-migration.md) · [平台边界](RS-T32-platform-view.md) · [性能](RS-T32-performance-report.md) · [回归](RS-T32-regression-report.md) · [限制](RS-T32-known-limitations.md) · [V1～V40](RS-T32-verification.md) · [证据](evidence/RS-T32) · [复核步骤](../../tools/t32/README.md)

|里程碑|提交及证据|
|---|---|
|T31 最终引用|da47470e84a6c223327edf0d2ecb2dd1488f4cf7，[52874402611](evidence/RS-T32/t31.json) 双通过|
|合入 main 与 T32 起点|同一 SHA，[52878026483](evidence/RS-T32/main.json) 双通过，[T31 关闭记录](RS-T31-architecture-review.md) 随 T32 归档|
|T32 实现|2d01f53369bc53ad0d82d0208e2ed8baab0f1d84，索引和最终生产版本 15300a9061d942e23a8a966b816f5ee7bcf3b37f|
|历史测试名称映射和文档|cb7937f4a9e77671f87d09fa77abd80075f3959f，[52879507129](evidence/RS-T32/ci.json) 双通过|
|最终证据提交|远端 SHA 和本次推送触发的运行号见交付回执，避免以先前作业冒充最终作业|

## 审核答复

|问题|结论|
|---|---|
|1 实现|Rust 静态 Command、Mode、Param 和 Handler 枚举。按输入词数索引，固定词优先。|
|2 开发成本|已有域新增一项声明和 Handler 分支，解构类型后调用业务操作，增加校验、帮助及执行测试。两例已独立编译。|
|3 同源性|匹配、校验、帮助、补全、分发共用注册数据。|
|4 参数|Handler 接收 Value 切片，有界整数、地址和前缀等已校验。业务继续构造模型并检查状态关联条件。|
|5 比例|33 项声明，展开可选项和枚举后 39/39，100%。|
|6 归属|Interface、Route、Forwarding 各自管理命令和 Handler。基础及配置会话留在 Management。|
|7 装配|Product 无差异。原有手工注入和选配保持。|
|8 表访问|解析库无依赖。管理端注入既有 Query 与配置句柄，业务 Handler 读业务状态。|
|9 PlatformView|明确身份、配置版本和业务摘要的只读归属。现有能力足够，没有新建全局门面。|
|10 公共接口|新增解析库与选配业务 CLI 模块以避免循环依赖。未增加平台公共 API。|
|11 并发|四会话 RIB 点查吞吐在 1K、10K 分别变化 −4.36%、+3.32%。业务混合变化 −3.94%、−0.81%。|
|12 调度|未新增进程、线程、运行时、周期任务、调度机制或传输协议。|
|13 主要问题|声明与 Value 解构仍要协同维护。小请求固定成本、短批抖动、全表显示及业务报告开销保留。TTY 只支持基础编辑。|
