# RS-T33 CLI 分页及流式查询

**CLOSED WITH KNOWN LIMITATIONS**。正式架构审核为 CONDITIONAL READY，已快进合入 main，详见[审核及双架构证据](RS-T33-architecture-review.md)。以下为提交审核时的技术记录。

|版本|提交和证据|
|---|---|
|T32 合入后 main 及 T33 基线|e11e651ec8e7b213869846d32796c2a835fda515，[T32 审核](RS-T32-architecture-review.md)|
|生产实现|08a7fa07e3f84183da769942fd261533b041ea49，[双架构 Verify 52886340491](evidence/RS-T33/ci.json)|
|补充测试和工具|2e4c801，最终证据提交另含直连路由就绪校验。最终远端 SHA 与对应 Verify 由推送后的独立回执绑定|

## 关键结论

旧全表路径在读锁内复制每一行，随后整表格式化、序列化并等待完整接收。RIB 和 FIB 现在直接复用 Patricia 有序分页，按前缀和长度定位严格后继，页尾键被删仍可继续，无表头重扫。业务一次克隆至多 256 行并额外探测一行，释放锁后才格式化、写入。客户端逐帧刷新。没有增加公共调度、线程、表、镜像、快照、持久游标或新传输体系。

- 256 条在百万表上已接近 512 条的扫描速度，单次持锁约为其一半。百万 RIB/FIB 全扫中位数 84.80/92.04 ms，尾页 12.08/12.04 µs。
- Linux 10K RIB/FIB 读锁中位数从 813/812 降至 20.9/24.6 µs。首批中位数从 9.49/13.25 降至 0.33/0.41 ms。
- 四会话混合查询时，10K 单条配置到 FIB 可见 P99 从 30.27 降至 4.05 ms。额外 RSS 采样峰值中位数从 9196 降至 152 KiB。完整吞吐未见稳定超过 10% 的退化，但混合单请求中位数增加 16.6%。直接写表改善幅度依规模而异。
- 停读时其他会话仍可点查、写入，超时和断开可回收。10K 测试停在 11/40 页，内核缓冲和实际帧长会影响该数。慢读仍占会话名额。主要成本在逐行格式化及下游消费。业务中途不可用会明确报错，先前显示的数据不撤回。
- 旧 Query::all、候选决策和应用报告保留各自的全量成本。T31 V32 保持 FAIL，V2、V45 仍为 NOT VERIFIED。T32 固定开销、语法和显式注册限制继续保留。

[查询审计](RS-T33-query-audit.md) · [分页与 RIB 示例](RS-T33-pagination-design.md) · [流式协议与代码](RS-T33-cli-streaming-design.md) · [正确性](RS-T33-correctness-report.md) · [性能](RS-T33-performance-report.md) · [历史回归](RS-T33-regression-report.md) · [未关闭事项](RS-T33-known-limitations.md) · [V1～V48](RS-T33-verification.md) · [证据](evidence/RS-T33) · [复现](../../tools/t33/README.md)
