# RS-T31 接口增量设计

## 输入和访问范围

ConfigSubscription.next_with 已按键合并并读取最新 Running。保留 Intent.ports，只将 Changes 的键交给串行 Manager。配置 Resync 重读配置，以旧键和新键的并集覆盖删除。接口表的粒度是 String → State，地址不是独立表项。对单键比较其 Settings、实际地址集和按接口名截取的所有权区间。可能访问该接口所有地址，尤其是整行发布和从地址保护。无需扫描其余接口。

原 published 副本改作 observed，表示收到的实际状态。新增 ifindex → 名称映射和本批脏键、失败重试键。通过原表的 ReadHandle 对最终值逐键比较，避免维护另一份发布历史。原来的 owned、uncertain 和 secondary 继续记录可删除地址、失去证据的地址和删除顺序。没有新表、Storage、任务、线程或常驻内核镜像。接口总数 N 下索引为 O(N)，普通按名查询为 O(log N)。地址向量的多次 contains 最坏为本接口地址数的二次比较，未改变容量和模型。

## 操作和观察

1. 创建订阅后初始发现。仅 Interface 的 socket 退出 IPv4 Route 多播组，Forwarding 保持原订阅。处理配置前、写入中从非阻塞 socket 消费排队事件，复用同一解析器。先处理解码缓冲，再读内核队列。收到错误即转入失步流程。
2. 以真实属性比较 Admin、MTU。只发不同字段。新增成功记录所有权，删除前以 NETLINK_GET_STRICT_CHK 和 ifa_index 限定该接口，核对目标存在及同前缀从地址。删除从地址优先。可以共存的不同前缀先加后删，避免删除唯一地址时的内核隐式撤路。同网段更换主地址仍有[已验证限制](RS-T31-known-limitations.md)。
3. ACK 不生成 State。LinkUpsert 更新 Admin、Oper、MTU、MAC，保留同一 ifindex 的地址。重命名使旧名失去所有权。LinkDeleted 清除索引、地址和所有权。已配置的缺失接口按键重试，重建后从新索引应用。AddressAdded 和 AddressDeleted 只改变对应集合。重复回声与外部事件均由观测值去重，不猜测通知来源，不凭相同地址获得删除权。已有接口外部偏离记为 Failed，继续沿用显式重新配置语义。
4. apply_batch 前已结束 Netlink I/O。脏键和配置键合并，最终值与公共表相同则跳过。只对这些键维护 applications，不再全表搜索失败项。Report 的读取方仍可复制全部结果。Ready 指可用观察，Applied 指本键配置满足，Oper 由内核独立报告。

## 恢复和边界

启动发现失败返回调用者。运行中 ENOBUFS、解析或连接异常、索引冲突、未知地址索引和积压超限使状态 Lost，撤销表项并隔离旧所有权。重连后重新发现，检查恢复期间收到的配置，再协调。停止复用 oneshot 与 Drop。全量发现最多重试 8 次，单次 drain 上限 512，失败键 500 ms 重试，正常路径无周期全量查询。首次发布前保留取消机会。无显式失步信号的静默内核变化仍有风险。

Route 的 Interfaces.refresh 按键取行，但 impact.rs 的 topology_change 仍调用 Topology::from_rows 并双向比较路径。随后按覆盖网关集合计算受影响路由。未改动该算法。不把全拓扑比较与全静态路由重算混为一谈。
