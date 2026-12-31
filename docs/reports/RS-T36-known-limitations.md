# RS-T36 历史限制与回归登记

按原任务和原编号定位，未编号的行用主题索引。证据为[对应任务行](RS-T36-task-traceability.md)的报告、矩阵和下方逐期原档。NV 表示 **NOT VERIFIED**。本表各项均建议**不阻断本次限定范围的 M3 关闭**，不豁免扩展场景的回归。除明确已有关闭记录的历史对照外全部保持开放。最后一列为重新评估条件，不是任务授权。

|来源与编号|触发及问题|实际影响|状态 / 复现入口|再评估条件|
|---|---|---|---|---|
|T1–7 表语义|共享可变值、批次部分失败、回绕或取批后取消|可能绕过版本、丢弃处理进度|契约限制，T7 架构审核|新模型、批写或异步消费者|
|T6.2/6.3|多订阅与全量同步|读锁拖延写者，C2 未生产化|条件保留，T6.2 配对|新增高频发布者|
|T8 V18|四读者同时写|写尾增大，旧相对回落未归因|开放，T8 migration、T35 D1–4|调整线程或并发预算|
|T9–11|事件丢失、名称索引重用、网关仅直连覆盖|漂移或可达性误判|开放，T16 一致性|接口类型或邻居联动|
|T12 V50、T13 V48、T14 V50、T20 V40、T28 V49|归档前无法核对自身最终 CI|原矩阵缺同提交回执|NV，分别查原矩阵，T28 后续见 T29 baseline|审计指定历史版本|
|T15 V35|停机统计早于 join|残留数异常|历史 FAIL，T15.1 处理，T16 明载关闭|更改停止顺序|
|T15 V44、T16|仍拥有完整匹配路由时被内核拒绝删除|真实撤回错误链未证实|NV，T16 install-fault、T30 注入均不可替代|改变撤回、清理、权限|
|T16|强杀、陈旧 UDS、历史路由或地址|拒绝启动、Conflict、归属不明|开放，router.log|自动接管或异常重启|
|T16|大流量 veth、持续换路、阻塞 I/O|UDP 可丢包，无无损切换或整体退出时限|限制，topology 与性能原档|引入 SLA 或设备部署|
|T17|生成式原型、小表与不可抢占阻塞|采用成本、停止时限|原型条件，T17 matrix|考虑采用原型时|
|T18–19、T22 L1–L2|公共回调、Resync 全扫|动态派发与持锁成本|开放，T22 optimization|热点表或慢消费者|
|T20、T22 L3–L5|大页、键克隆、写锁内异常|写等待或锁中毒封闭|开放，T22 reliability|页长、后端或恢复变更|
|T21、T22 L6–L9、T28|宽前缀遍历、键规范错误|临时分配、匹配风险，百万 descendants 写等待中位 32.397 ms|开放，T35 D 组|新地址族或大范围查|
|T22 L10–11|要求复合索引或更多核|无该后端，争用结果不可外推|保留，T22|实际有序散列负载|
|T23–24|复杂值复制、ABA、慢校验、重入|按值冲突，串行锁延迟，错误可封闭|开放，事务报告|新增跨表校验|
|T25|取走 Changes 后失败、大表 Resync|业务需主动重读，写尾与无订阅成本|开放，subscription 报告|协议订阅接入|
|T26|超历史预算、启动全量构建、掉电|历史截断，保存耐久性需检查|掉电 NV，persistence 报告|历史预算或存储介质变化|
|T26 CI|ARM64 M2 组网失败|单次 CI 不稳定，另有三次复查|原失败保留，4bd5b07|拓扑再次波动|
|T27 CFG-L1～L8、T28/29/30/31 V2、T29-L1～L7|正式逐号原文缺失|无法核对编号对应|NV，T27 closure、T30 review|收到原审核材料|
|T27|跨域提交、候选实时底图、超预算回滚|业务异步、未编辑值漂移、历史不可用|保留，config-center-final|多域配置或扩大上限|
|T27|Save、离线转换、DirectorySync 异常|阻塞写者，断开后保存可继续，硬链接要求同文件系统|保留，startup-migration|更改格式或目录|
|T29|共享下一跳、直连扫描、拓扑变化|最坏全目的重算，百万内存恢复约 1.65 s|开放，T35 内存 Route|协议扇出、递归|
|T29|候选全量显示|克隆阻塞 watch，万条额外 RSS 最大 6696 KiB|开放，T35 peaks|候选放大|
|T29/30|配置积压或 RIB 溢出、ENOBUFS|状态重扫或内核重建，持续过载未保证|开放，T30 recovery|更大事务或事件突发|
|T30 R1、ADJ-35|外部写者占同位置或等值重建|可能误覆盖或误删|部署限制，R1 07–10|引入第二写者|
|T30 R2|串行 Netlink ACK|批量收敛时间随写数增长|开放，T35 routing|协议批量学习|
|T30 R2|完整 Report、错误集合及长期持有|全量处理、Arc 写时复制与内存增长|开放，R2 implementation|扩大故障规模|
|T31 V32|同子网唯一主地址 .1/29 换 .3/29|内核网关静态消失，RIB/FIB 仍报安装，流量中断|**FAIL**，[renumber 与 A 对照](RS-T31-architecture-review.md)|接口地址、网关或 FIB 改动必回归|
|T31 V45|重放与历史耗时对比|精确耗时等价未证|NV，T31 regression|要求性能等价|
|T31|外部漂移、批量事件与静默撤路|观察窗口、重试及索引重建风险|开放，interface-audit|新增虚接口或重命名|
|T32|固定解析、有限语法和静态注册|10K 点查解析中位 400 ns，补全与模式受限|保留，cli-design|扩展语法|
|T33|并发更新时翻页|跨页跳过或显示旧行，中途失败保留部分输出|限制，pages33|一致导出需求|
|T33|旧客户端遇续帧、慢读、非分页输出|截断、错位、占用会话或超帧|配套升级，streaming-design|协议变更|
|T34 V33|四读伴随新增|首组 +13.7% 未稳定复现|NV，仅引用原性能报告|出现独立生产证据|
|T34|固定 Router、低层工厂混配、启动采样|无可选 SKU，不能证明全路径同步|限制，assembly34|第二产品或换源|
|T35 V26|历史 A/B/A 波动|无法稳定归因调度或版本|NV，仅引用 aba、diagnostic|新增因果证据|
|T35|并发全读与写|单增 P99 0.400→8.096 ms|开放，concurrency|混合业务预算|
|T35|x86_64 性能、四核及以上|无实机扩展结论|NV，environment|对应硬件部署|
|T35|百万真实产品、最大接口和路由同时加载|无容量或转发承诺|NV，D 组仅内存|扩容|
|T35|有限时长、峰值采样和恢复|不能排除慢泄漏、短峰、内部丢失及备用切换延迟|开放，stability|多日运行或连续性指标|

## 逐期原档

原文中的子项、复现参数、历史阶段限制和未验证范围随下列档案整项继承。旧实现的描述以当期版本为准。

- [RS-T16 原文](RS-T16-known-limitations.md) · [复核矩阵](RS-T16-verification.md)

- [RS-T20 原文](RS-T20-known-limitations.md) · [复核矩阵](RS-T20-verification.md)

- [RS-T21 原文](RS-T21-known-limitations.md) · [复核矩阵](RS-T21-verification.md)

- [RS-T22 原文](RS-T22-known-limitations.md) · [复核矩阵](RS-T22-verification.md)

- [RS-T23 原文](RS-T23-known-limitations.md) · [复核矩阵](RS-T23-verification.md)

- [RS-T24 原文](RS-T24-known-limitations.md) · [复核矩阵](RS-T24-verification.md)

- [RS-T25 原文](RS-T25-known-limitations.md) · [复核矩阵](RS-T25-verification.md)

- [RS-T26 原文](RS-T26-known-limitations.md) · [复核矩阵](RS-T26-verification.md)

- [RS-T27 原文](RS-T27-known-limitations.md) · [复核矩阵](RS-T27-verification.md)

- [RS-T28 原文](RS-T28-known-limitations.md) · [复核矩阵](RS-T28-verification.md)

- [RS-T29 原文](RS-T29-known-limitations.md) · [复核矩阵](RS-T29-verification.md)

- [RS-T30 原文](RS-T30-known-limitations.md) · [复核矩阵](RS-T30-verification.md)

- [RS-T31 原文](RS-T31-known-limitations.md) · [复核矩阵](RS-T31-verification.md)

- [RS-T32 原文](RS-T32-known-limitations.md) · [复核矩阵](RS-T32-verification.md)

- [RS-T33 原文](RS-T33-known-limitations.md) · [复核矩阵](RS-T33-verification.md)

- [RS-T34 原文](RS-T34-known-limitations.md) · [复核矩阵](RS-T34-verification.md)

- [RS-T35 原文](RS-T35-known-limitations.md) · [复核矩阵](RS-T35-verification.md)
