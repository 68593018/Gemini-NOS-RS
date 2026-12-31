# RS-T31 Interface 增量同步及状态管理

**[正式审核](RS-T31-architecture-review.md) CONDITIONAL READY，CLOSED WITH KNOWN LIMITATIONS。** V32 在 RS-T30 基线和本分支均可复现。唯一主地址在同网段内更换时，真实 Linux main 表会失去经原网关的静态路由，而 RIB、FIB 仍显示已安装。缺口可能影响实际转发。详见[反例与最小建议](RS-T31-known-limitations.md)。

[前置关闭记录](RS-T30-architecture-review.md) · [基线](RS-T31-baseline-report.md) · [现状审计](RS-T31-interface-audit.md) · [设计](RS-T31-incremental-design.md) · [性能](RS-T31-performance-report.md) · [稳定性](RS-T31-stability-report.md) · [兼容性](RS-T31-compatibility-report.md) · [V1～V56](RS-T31-verification.md) · [原始证据](evidence/RS-T31) · [复现步骤](../../tools/t31/README.md)

|阶段|提交或结果|
|---|---|
|RS-T30 已合入 main，RS-T31 基线|53344841b1c8fcada1c968bb147e45391089d7d6，Verify 52868073660 双通过|
|T30 审核归档|4f62a42，CLOSED WITH KNOWN LIMITATIONS，V2 NOT VERIFIED|
|Interface 和 Linux 适配|b49b527ed68f10faf988e48821357309ba5ed86f|
|可共存地址先加后删|4b839e3614f2afe180c94954981d095efb8b1604|
|实现和验证工具|1c8aad97f10f7ab262b49dc70c3d9f8cfd3503cf，[Verify 52871094201](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52871094201) 双通过|
|证据归档|da47470，Verify 52874402611，见 V56|

## 审核问题

|问题|实测与结论|
|---|---|
|1 原实现的全量处理|配置订阅按键，但单次 MTU 修改触发 3 组完整 Link 和地址读取并遍历目标、运行态和应用结果。|
|2 生产代码|只改 network/interface 的 lib、reconcile 和 platform/linux 的 connection、event、interface，共 5 个文件。|
|3 单接口|只协调变化键、真实事件和独立失败重试键，正常单键不处理其他接口。|
|4 单地址|实际写目标地址，删除保护访问该口的 IPv4 地址集。表项仍按接口整行发布。|
|5 内核查询|单键全量 Link、地址请求均为 0。删除和更换各一次严格 ifindex 地址查询。|
|6 数据表|按键比较已发布值，去重后 apply_batch。普通路径无全表复制或全表发布。跨业务仍有 Route 拓扑重建。|
|7 运行态|ACK 只判操作，物理状态来自通知。超时、ENOBUFS 和 ifindex 重用有实测。|
|8 Interface 到 RIB/FIB|共享 1 条静态时，Down P50 0.026/1.464 ms，Up 0.034/0.172 ms。为独立插桩批发布口径。|
|9 1000 接口|单 MTU 38.56 µs，Admin Up/Down 154.80/75.04 µs，地址增删改 51.84/35.92/67.16 µs。|
|10 大范围故障|万条共享网关无插桩撤销 P50 21.262 → 20.903 ms，恢复 165.602 → 141.925 ms。千条撤销基本持平。|
|11 历史性能|万路由静态增删改至 FIB 0.205/0.302/0.218 ms。百万热键修改 440 ns。没有证据保证全部历史数值不增加。|
|12 新机制|复用已有副本，新增私有索引和键集合。未新增公共表、Storage、线程、进程或完整镜像。|
|13 余下成本|串行请求、删除保护、行内地址比较、Route 拓扑重建和真实的大范围依赖变更。首要风险仍为 V32。|

500 批随机差分及其重放均通过。随机分布没有覆盖 V32 中同网段的第二个主机地址，独立定向失败优先。已快进合入 main。
