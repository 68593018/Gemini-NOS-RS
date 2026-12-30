# RS-T30 局部确认架构裁决申请

**历史申请已由 RS-ADJ-33 取代。** 原反例和以下申请原文仅供追溯。不同 metric 共存不再自动冲突，取消局部完整性原型。当前待决定的是[修改与删除所有权](RS-T30-R1-architecture-decisions.md)。

## 原始记录

**待裁决，生产改动暂停。** 依据任务 5.4、第六节及 [RS-ADJ-23、27](RS-T16-architecture-decisions.md)，请裁决允许验证的 Linux 观察途径和确认条件。没有将 ACK、事件或单次选路结果当成完整事实。

## 可重复反例

在新建的隔离 netns 中执行 [ambiguity.sh](../../tools/t30/ambiguity.sh)。先建一条 198.51.100.0/24、协议 242、metric 4242 的模拟路径，再加入同前缀 metric 5000 的外部路径。两次 fibmatch 完全相同，完整枚举分别返回一条和两条，见 [日志](evidence/RS-T30/ambiguity.log)。实验只验证可见性，手工注入的协议 242 路由没有取得 Manager 所有权。

即使第一条原已由 Manager 确认持有，第二种状态也必须判 Conflict。对更具体路由遮挡、策略选路和自动生成的本地路由也不能从一次选路推断 main 精确集合。ip route show exact 在此只用作实验对照。现有 [Linux::routes](../../crates/platform/src/linux/route.rs) 对 IPv4 发 Dump，解析后才过滤表号。没有返回某个前缀完整多路径集合的局部读取接口。

[change](../../crates/platform/src/linux/connection.rs) 请求 ACK。[Events](../../crates/platform/src/linux/event.rs) 用另一套接收队列，既无跨套接字处理进度凭据，也没有公开的快照边界。ACK 无法排除其他写者并发新增。收到自身路径的通知同样无法证明外部项不存在。等待固定时间或清空当前可读通知不能建立这种证明。ENOBUFS 后必须废弃观察基础。

## 请求决定

建议批准仅在隔离原型中验证启动订阅加全量基线、外部冲突摘要、按键事件与可验证的同步边界。不得建设全量内核镜像。需证明同步边界覆盖之前的变更，能区分替换与并存，识别不支持的属性、相同 metric 歧义、ifindex 重用、通知丢失和身份失效。以每批独立 Dump 为实验真值。若无法证明，请裁决是否另立 Linux 适配能力专项。在此之前保留现行全量确认，普通变化一律回退 Dump 无法通过 V20。
