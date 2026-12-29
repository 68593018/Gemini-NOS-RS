# RS-T19 · 读取与订阅 API

```text
Writer<S,B> (WriteHandle，唯一) ──写锁──┐
                                       ├─ RwLock → Table<S,B> + version
Reader<S> ── Arc → ReadHandle<S,B> ─读锁┘           │
OrderedReader / PrefixReader ─┘                     ↓ 批次发布
PublicSubscription<S> → Box → Subscription<S,B> → 独立 slot
                                  └─ ReadHandle   pending + Notify
```

|已有接口，原样保留|新增入口|使用条件|
|---|---|---|
|Table、share_table|Tables::create 系列|业务所有者注册公共表|
|WriteHandle::apply_batch 等|相同 WriteHandle|只能移动，没有 Clone 或由 Reader 提升的路径|
|ReadHandle<S,B>|Reader<S>|精确查询 with_entry、全表 with_all、version、len、is_empty|
|ReadHandle::with_entries、contains|仍可用原泛型 API|公共视图按需提供子集|
|自行克隆|Reader::get_cloned|仅 Entry 实现 Clone 时可调用|
|无有序或前缀视图|OrderedReader、PrefixReader|均可直接调用 Basic 读取和 subscribe|
|Subscription<S,B>|PublicSubscription<S>|相同 next、resync、SubscriptionUpdate 和 Poisoned 处理|

with_entry 在同一次读锁内调用一次同步闭包，未命中传 None。可返回必要字段、独立的值或自选的不可变 Arc。不能返回依赖借用生命周期的引用或 Future。阻塞、重入及通过内部可变性绕过版本或订阅由使用者禁止，Rust 类型系统不检测所有这类行为。中毒后停止使用表。with_all 返回扫描对应的版本。

range 和 page 都要求 NonZeroUsize。page 将原始范围与严格大于 last_key 的区间相交，调用后端索引并至多访问本页条数。每次更新游标只克隆键。反转或空区间返回零条。满页不保证还有下一条，空页无游标。已删除的键仍然可作界限。分页间可见新写入，也可能错过游标前的新增键。锁内只提取字段，锁外再格式化或输出。

## M1 语义保持

- 订阅创建时装箱一次原 Subscription。next 是具体 async fn，调用原 take，必要时等待同一 Notify。每槽单消费者，notify_one 保留检查与等待之间的许可。取消 Pending 不确认数据。Drop 沿用原槽注销。
- 初始、溢出和版本回绕后持续返回 ResyncRequired。resync 在同一读锁内遍历并将 pending 重置到快照版本。调用者用快照替换旧派生状态，包括删除过的项。
- take 在读锁下交付非空变化集并推进版本。每订阅者按独立容量合并同键，变化表示需重读的键。关闭时先处理重同步或剩余变化，随后持续 Closed。
- 同一批次共用写锁，读者不可见中间状态。成功变更逐项推进版本，单项失败不会回滚已成功的其他项。写入、注册、唤醒及注销沿用原锁序。未引入后台任务。
- 对照证据见 [1,000 轮差分](evidence/RS-T19/public-test.log)、[编译反例](evidence/RS-T19/compile.log)、[并发与回绕](evidence/RS-T19/public-release.log)及[分配探针](evidence/RS-T19/alloc.log)。通知内容自身的集合分配和等待 Future 的分配分开统计。
