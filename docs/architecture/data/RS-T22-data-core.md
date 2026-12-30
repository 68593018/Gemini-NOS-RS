# Data Core 的共享表与公共访问边界

业务所有者定义 `TableSpec` 并选择存储。默认采用标准库 HashMap。Product 只装配，Platform 只依赖契约。以下接口均从 `nos_platform::data` 导出，PrefixKey 在 `nos_contract` 定义。详见[使用指南](../../user-guide/data-core.md)和[验收报告](../../reports/RS-T22-data-core-acceptance.md)。

| 接口 | 责任 |
|---|---|
| TableSpec、Table、WriteError | Key、Entry 和名称，独占表 new / with_storage，借用 get / contains / iter / len / is_empty，insert / update / upsert / remove |
| Storage | get / contains / insert / remove / len / is_empty / iter，唯一 Key 等价关系 |
| OrderedStorage、Bounds | range / seek / next，具有索引的后继访问 |
| PrefixKey、PrefixStorage、PatriciaTrie | MAX_BITS / prefix_len / bit_at / is_canonical，longest_match / parent / ancestors / descendants |
| share_table、ReadHandle | 转移所有权，version / with_entry / with_entries / with_all / contains / len / is_empty / subscribe |
| WriteHandle、Mutation、Outcome、SharedWriteError、Poisoned | 唯一写端，insert / update / remove / upsert / upsert_if_changed / apply_batch |
| Tables、Request、Prepared、Capability、DirectoryError | create / create_with / create_ordered / create_prefix / create_ordered_prefix，require / require_ordered / require_prefix，prepare 消耗可变目录，reader 按实例检查请求 |
| Reader | with_entry / get_cloned / with_all / len / is_empty / version / subscribe |
| OrderedReader、Page | range / seek / next / page，页返回 count 和 last_key |
| PrefixReader | longest_match / parent / ancestors / descendants |
| Subscription、PublicSubscription、SubscriptionUpdate | resync / next，返回 Changes、ResyncRequired 或 Closed |

Ordered 和 Prefix 各自扩展 Basic，二者可独立注册。即便底层索引具备能力，所有者也必须显式发布。公共视图共享读端，解析后只持有缓存的 Arc，释放 Prepared 后仍可访问。ReadHandle 保留静态后端参数。测试计数器不属于业务接口。

每表一个 RwLock 保护数据和版本。Writer 取得写锁后捕获订阅槽，应用变更，按成功操作推进版本并发布，解锁后唤醒。读端在同一读锁内遍历并确认 Resync 版本。等待者只在就绪时取走独立的变化集合。Writer 析构关闭注册表并唤醒等待者，正常关闭可先排空变化。锁中毒时读写和订阅停止，不能将关闭或错误解释成空表。事务回滚、跨表快照和跨实例共享均无保证。

索引实现见 [BTreeMap 设计](../../reports/RS-T20-storage-report.md)和 [Patricia 设计](../../reports/RS-T21-patricia-design.md)。RS-T22 未改变索引、表装配或并发协议。

## RS-T28 使用实例

RIB 与 FIB 各注册一个独立的 PatriciaTrie，分别由 Route 和 Forwarding 持有写者。局部 Tables 只在各表创建阶段提供同实例的 OrderedReader 和 PrefixReader。Product 显式接线，Interface 保留原句柄。Data Core 的共享内核、公开契约和所有权边界没有改变。详见[迁移图](../../reports/RS-T28-rib-fib-migration.md)和[有界子树查询](../../reports/RS-T28-prefix-query-report.md)。
