# Gemini-NOS-RS Platform Data Core 详细设计说明书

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

## M3 生命周期与业务实例

TableSpec 的 Key 和 Entry 是键和值的编译期约束。普通状态表不替业务做语义校验。Prefix 构造时规范化，配置另以注册规则检查条目和集合。独占 Table 转移给 share_table 后写端不可克隆，读端可克隆。最后一个共享引用释放底层对象，写端关闭后读者仍可能持有最终数据。回调借用不得逃逸，禁止在锁内等待网络、重入写表或跨 await 保存借用。

|生产后端|能力与读锁范围|选择依据|
|---|---|---|
|HashMap|平均常数精确查，遍历无序，整扫持锁|接口按名访问，桶预留空间，不能假设可按键续读|
|BTreeMap|对数寻址，范围和有序后继，回调期间持锁|有序非前缀键，节点和比较成本换取范围定位|
|PatriciaTrie|规范位串精确、LPM、祖先和后代、有序后继|RIB/FIB，压缩公共路径，分支仍需空间，大子树成本随访问量增长|

HashMap 加额外有序索引没有独立生产后端。后端由表所有者选择。目录能力与物理数据结构分离。单表读可并发，整批写隔离但逐项返回结果，不做失败回滚。修改版本按成功变更推进，同键多次操作只需通知一个键，最终值由消费者重读，版本差不能作键数。回绕、槽容量超限使增量基准无效。注册受表读锁保护，初始或失步时 resync 在同一读锁内扫描和确认版本，后到写入进入新窗口。单槽溢出不污染其他读者。Notify 唤醒等待 next 的业务任务，取批就是确认，后续失败须主动重建。读到更晚状态合法。区别配置全局提交版本、接口状态表版本、RIB 与 FIB 各自的版本。

以下为 4144e1c 源码逐段摘录。路径相对仓库根，行号用于回查上下文。

### 规格 RibTable

[crates/model/router/route/src/lib.rs L132–137](../../../crates/model/router/route/src/lib.rs#L132)

```rust
pub struct RibTable;
impl TableSpec for RibTable {
    type Key = Prefix;
    type Entry = Entry;
    const NAME: &'static str = "IPv4 RIB";
}
```

### 普通读写端 Interface Manager::prepare

[crates/network/interface/src/lib.rs L146–155](../../../crates/network/interface/src/lib.rs#L146)

```rust
    pub fn prepare(
        config: &ConfigTable<InterfaceConfigTable>,
        open: fn() -> linux::Result<Sockets>,
    ) -> Result<(Self, Query), Error> {
        let subscription = config
            .subscribe(256.try_into().unwrap())
            .map_err(Error::Subscription)?;
        let (writer, reader) = share_table(Table::<InterfaceTable>::new());
        Self::new(subscription, writer, reader, open)
    }
```

### 独立目录、唯一写端及两个只读视图 create_rib

[crates/router/route/src/lib.rs L112–129](../../../crates/router/route/src/lib.rs#L112)

```rust
pub fn create_rib() -> (RibWriter, RibReader) {
    let mut tables = Tables::new();
    let writer = tables
        .create_ordered_prefix::<RibTable, _>(PatriciaTrie::default())
        .expect("fresh directory");
    let ordered = tables.require_ordered::<RibTable>();
    let prefixes = tables.require_prefix::<RibTable>();
    let views = tables
        .prepare()
        .expect("both capabilities registered above");
    (
        writer,
        RibReader {
            ordered: views.reader(&ordered).expect("same directory"),
            prefixes: views.reader(&prefixes).expect("same directory"),
        },
    )
}
```

### 差异生成 Manager::publish_delta

[crates/router/route/src/lib.rs L403–416](../../../crates/router/route/src/lib.rs#L403)

```rust
    fn publish_delta(&mut self, keys: &BTreeSet<Prefix>, mut selected: Rib) -> Result<(), Error> {
        let mut ops = Vec::new();
        for p in keys {
            match selected.remove(p) {
                Some(row) if self.published.get(p) != Some(&row) => {
                    self.published.insert(*p, row.clone());
                    ops.push(Mutation::Upsert(*p, row));
                }
                None if self.published.remove(p).is_some() => ops.push(Mutation::Remove(*p)),
                _ => {}
            }
        }
        self.apply(ops)
    }
```

### 批量更新 Manager::apply

[crates/router/route/src/lib.rs L432–443](../../../crates/router/route/src/lib.rs#L432)

```rust
    fn apply(&mut self, ops: Vec<Mutation<Prefix, Entry>>) -> Result<(), Error> {
        let count = ops.len();
        if count != 0 {
            self.writer.apply_batch(ops)?;
        }
        let version = self.reader.ordered.version()?;
        self.view.send_modify(|v| {
            v.report.rib_version = version;
            v.report.changes += count as u64;
        });
        Ok(())
    }
```

### 上游订阅和首次同步 Manager::drive

[crates/router/forwarding/src/lib.rs L398–405](../../../crates/router/forwarding/src/lib.rs#L398)

```rust
            let mut input = self.inputs.borrow_and_update().clone();
            let mut sub = input.table.ordered().subscribe(self.capacity)?;
            let mut closed = false;
            let mut dirty = Dirty::default();
            let mut version = sub.resync(|p, _| {
                dirty.keys.insert(*p);
            })?;
            self.full(&mut dirty)?;
```

### 增量与溢出分支 Manager::drive

[crates/router/forwarding/src/lib.rs L485–493](../../../crates/router/forwarding/src/lib.rs#L485)

```rust
                    change=sub.next(),if !closed=>match change?{
                        SubscriptionUpdate::Closed=>closed=true,
                        SubscriptionUpdate::ResyncRequired=>{
                            self.report.stats.overflows+=1;
                            version=sub.resync(|p,_|{dirty.keys.insert(*p);})?;
                            self.full(&mut dirty)?;
                        }
                        SubscriptionUpdate::Changes{keys,version:v}=>{version=v;dirty.keys.extend(keys);}
                    },
```

### 补齐撤销键 Manager::full

[crates/router/forwarding/src/lib.rs L505–512](../../../crates/router/forwarding/src/lib.rs#L505)

```rust
    fn full(&self, d: &mut Dirty) -> Result<(), Error> {
        self.fib.ordered.with_all(|p, _| {
            d.keys.insert(*p);
        })?;
        d.keys.extend(&self.retry);
        d.keys.extend(self.tx.borrow().applications.keys());
        Ok(())
    }
```

### 按排他下界分页 RibReader::page

[crates/router/route/src/lib.rs L78–105](../../../crates/router/route/src/lib.rs#L78)

```rust
    pub fn page(
        &self,
        after: Option<Prefix>,
        size: usize,
    ) -> Result<(Vec<Entry>, Option<Prefix>), &'static str> {
        use std::ops::Bound::Unbounded;
        if !(1..=1024).contains(&size) {
            return Err("page size must be 1..1024");
        }
        let mut rows = Vec::with_capacity(size);
        let mut last = None;
        // Look ahead under the same guard without cloning the extra row.
        let page = self
            .ordered
            .page(
                (Unbounded, Unbounded),
                after.as_ref(),
                NonZeroUsize::new(size + 1).unwrap(),
                |key, row| {
                    if rows.len() < size {
                        rows.push(row.clone());
                        last = Some(*key);
                    }
                },
            )
            .map_err(|_| "RIB unavailable")?;
        Ok((rows, if page.count > size { last } else { None }))
    }
```
