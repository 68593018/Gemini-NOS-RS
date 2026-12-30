# RS-T28 RIB 与 FIB 迁移

## 审核基线 aa357ea

```text
Product ── share_table(Table::<RibTable>::new()) ── HashMap<Prefix,Entry>
  │           Route 持有 Writer，Forwarding 和 Route Query 持有 ReadHandle
  └────── share_table(Table::<FibTable>::new()) ── HashMap<Prefix,Confirmed>
              Forwarding 持有 Writer，Forwarding Query 持有 ReadHandle
```

两张表均由 products/router/src/product.rs 构造。RibTable 定义在 crates/model/router/route，FibTable 定义在 crates/model/router/forwarding。Prefix 的网络地址和长度为私有字段，构造与 serde 解码共用 new，原来没有 PrefixKey。Entry 包含目的前缀、来源、下一跳网关、接口名与索引。Confirmed 额外携带内核表、协议及 metric。

Route 从 Interface 订阅和配置订阅生成计算输入，select::calculate 全量选路。publish 用现有 published 与本轮结果比较，将差异交给 apply_batch。Forwarding 通过 watch 传入的 RIB 读句柄订阅变化，对照 Route 状态和版本，Resync 到临时 BTreeMap 后进行全量内核核对。先移除无法确认的存量，再按所有权决定增删，操作后重新读取 Snapshot 并 confirm，最后发布 FIB。已有工作集和临时映射不提供查询入口，均保留原用途。

两个 Query 的 get 都通过 with_entry 克隆单条。all 通过 with_all 克隆全表，解锁后按 destination 排序。Management 的 cli/route.rs 与 cli/forwarding.rs 用 get 或 all 再格式化。路由候选、应用状态及失败列表继续使用业务已有的有序映射。未发现依赖 HashMap 遍历顺序的生产逻辑。测试中 route-check 的快慢订阅、route-scale、forwarding-check、management-check 和生命周期用例直接依赖默认后端，需随创建入口调整。见 before.txt。

## Data Core 审计

RS-T21 8202a49 的 PatriciaTrie 在独立节点中保存代表键、深度、可选值和两个子节点，按位压缩分支。RS-T22 4887f818 至本次基线的 crates/contract、crates/platform/src/data 无差异。OrderedStorage 的 range 通过 walk 从下界定位，PrefixStorage 的 covering 用于最长匹配和父级定位。普通 Storage::iter 契约没有顺序保证。公共 OrderedReader 与 PrefixReader 由 Tables::create_ordered_prefix 注册到同一实例，ReadHandle 的内部读锁入口及公共 Reader 构造函数均非业务可见。参见 [T21 限制](RS-T21-known-limitations.md) 和 [T22 限制](RS-T22-known-limitations.md)。
