# RS-T31 Interface 现状审计

审计对象为 53344841。先检查 crates/network/interface/src/{lib,reconcile}.rs、crates/platform/src/linux/{connection,event,interface}.rs 和模型，再用真实 Linux namespace 对照。下表的数值取自 [strace 汇总](evidence/RS-T31/structure.csv)，原记录为 trace{A,B}{规模}.log、配套 CSV、base-interface、base-repeat、extra 和 [交付矩阵](RS-T31-verification.md)。每一组指一次 Link 和一次 IPv4 地址全量请求。配置/表访问范围依据调用链，未用系统调用次数冒充内存访问计数。

|场景|原处理方式|实测访问范围与源码解释|是否需要优化|
|---|---|---|---|
|单接口配置|next_with 按键读取，pending、apply、confirm 重遍历|Admin 或 MTU 3 组，写 1 次，发布 1 行|是，保留订阅|
|单接口状态|外部 ip 修改 MTU，事件触发 discover|1 组，无写，发布 1 行|是|
|单地址新增|配置前后发现，回声使发现重试|3 组，新增 1 次|是|
|单地址删除|另经 addresses(Some) → link → links 和全地址过滤|4 组，删除 1 次|是，保留主从保护|
|单地址修改|老地址删除后新增|4 组，写 2 次，单键发布|是，另见静态路由反例|
|批量接口|对全部配置及所有权集合比较，写完才读通知|10 个接口 3 组，1000 规模改 100 项触发恢复，100 次写对应 2002 行更新|是|
|冷启动恢复|全量发现、应用、再次发现|空配置 2 组，初始表含 lo。启动恢复另见 base-repeat|保留首次发现，省去常规第二组|
|订阅溢出|配置 Resync 重读，慢表订阅者主动重建|base-repeat 的慢订阅重同步核对全部行。旧版配置溢出未独立量化，B 的 extra 覆盖 257 键增删|保留重读，重算删除键|
|Netlink 通知丢失|撤销、重连、重建所有权边界|base-repeat 及 extra 强制造成 ENOBUFS，Lost 时表空，再次 Ready|保留恢复，减少积压|

原代码已具备唯一写者、差异比较后 apply_batch、空操作不调用 writer、只写实际属性差异和借用地址保护。Config 没有每次克隆全表，但接收端在处理一个变化键后仍遍历全部目标、全部 owned 和 applications。discover 构建完整 Rows，publish 双向遍历后替换副本。Link 事件会 retain 全部 owned，单地址删除事件同样全扫。一次本地写通常没有再次写同一配置，但实际会重做发现。Linux 接口创建和删除没有产品命令，本轮只测试外部创建、重命名、删除和 ifindex 重用。

A 第一次额外功能复跑中，连续把 newdev 的 MTU 改回原值后，报告计数从 21 到 22，触发原断言，见 base-interface。保留失败，base-repeat 完成全套测试。B 沿用该断言并通过。早期冷启动取消时序反例见 cancellation-first，已在初始发布前恢复让出执行权，未放宽测试。

变化后正常单键不再全量发现。只有实际删除需要严格索引的地址检查。无变化的重复设置在 Config 被拦截，重复 Link 的版本行为另有 duplicate_events_do_not_republish_or_transfer_ownership 单测。详见[增量设计](RS-T31-incremental-design.md)。
