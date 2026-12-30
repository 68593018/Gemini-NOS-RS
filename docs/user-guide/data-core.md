# Data Core 选型和使用

| 需求 | 所有者选择 | 约束 |
|---|---|---|
| 普通业务表、精确查询 | HashMap（默认） | 无顺序和前缀保证 |
| 配置表、区间和有序后继 | BTreeMap | Key 具备与 Eq 一致的 Ord |
| 路由前缀、LPM、父子依赖 | Patricia Trie | 按地址族分表，精确查找和节点内存成本较高 |
| 大规模分页 | BTreeMap，已有前缀索引时可选 Patricia Trie | 申请 OrderedReader，按需另取 PrefixReader |

## 读取与分页

业务内部已经持有静态表类型时可用 ReadHandle。跨模块只申请必要能力，在准备阶段解析一次并复用公共 Reader。借用读取允许非 Clone Entry。只返回独立拥有的结果，确需完整副本时用 get_cloned。回调在读锁内执行，应限于取字段、轻量计算或向预留空间复制。禁止 await、阻塞 I/O、重入、等待写端或经内部可变性修改共享值。格式化和发送移至锁外。写端比较函数也必须短小且不可重入。

建议先以 64 项一页测量写入 P99，再尝试 128 或 256。1024 项需按目标负载验证。以上仅为调优起点。seek 包含等值，next 严格大于。page 首次传 None，下一页传上页 last_key，保持原 bounds。空页结束，满页可能正好读完。删除游标仍能定位后继。每页单独持锁，游标之前的新键可能不可见，之后的修改可能出现在后页。严格子前缀用 (Excluded(父前缀), Included(范围内最大主机))，宿主前缀自身没有严格子项。无需跨页持锁或服务端游标。

## 更新与订阅

Writer 唯一，批量写在正常路径一并可见。逐项检查 Outcome，被拒绝项不推进版本，先前成功项保留。版本按成功变更推进，回绕触发全量同步。订阅是单消费者，各自确认。首次和溢出收到 ResyncRequired 时，使用 resync 在锁内读取全表并接受返回版本。不要用多页结果确认版本。Changes 的同键变化合并，键可能已删除，按当前数据刷新。不保证逐次事件重放。取消 next 后可再次等待。Closed 表示写端已退出，停止等待。大表同步应避免集中触发，预留复制容量，重计算移至锁外。

## 数据和故障边界

在构造和反序列化处同时拒绝超长、非零 Host Bits 和地址族不符的输入。bit_at 覆盖全部地址位，越界返回 None。Eq / Hash 按规范地址及长度，Ord 按地址高位优先，同地址短前缀在前。长度优先会破坏区间语义。RS-T28 须对实际 Model 验证这些契约。

Panic 可能留下部分写入。遇到 Poisoned 应停用该表、上报并保留诊断，不能清毒重用或把错误视为空结果。观察 Writer Task 的 JoinError，单凭 Closed 无法区分外部异常和正常退出。多线程可并行处理互不依赖的工作，单表写入仍串行。当前线程模式也要主动让出执行权。线程数按可用核和尾延迟实测，不把增加 Reader 当作无成本扩容。

[接口与并发边界](../architecture/data/RS-T22-data-core.md) · [性能与限制](../reports/RS-T22-performance-report.md)

## RS-T25 配置变化订阅

业务在初始化时缓存 `ConfigTable<S>`，调用 `table.subscribe(NonZeroUsize::new(1024).unwrap())?`。容量按未消费的不同 Key 计数。一个 `ConfigSubscription<S>` 由一个消费者持有，多个消费者分别订阅。业务在已有 Tokio runtime 中循环等待 `sub.next().await?`，匹配 `nos_platform::data::SubscriptionUpdate`。

- 收到 `ResyncRequired` 时创建空的派生状态，在 `sub.resync(|key, entry| { /* 同步提取 */ Ok(()) })?` 成功后替换旧状态，避免保留已删除项。返回值是扫描对应的统一版本。回调只做短时同步提取，禁止重入、I/O 或等待。失败可重试，实例故障须退出。
- `Changes { keys, version }` 返回时即确认。对每个 Key 读取最新 Running，缺失即删除。处理失败或取消后若不能保证已应用整批，应主动 resync。相邻版本允许跳跃，变化可合并。多个表需要同一视图时在一次 `center.with_running(|v| { ... })` 中顺序调用 `v.with_entry(...)`，同时提取 `v.version()`。离开作用域再执行异步业务。
- `Closed` 表示中心已释放且待处理状态已消费。`Err(ConfigError::Unavailable)` 表示实例不可用，停止消费。唤醒本身不保证每次提交都被单独观察。取消尚未完成的等待保留待处理状态，释放订阅自动注销。

运行 `cargo run --release -p nos-platform --example t25` 查看[合成业务示例](../../crates/platform/examples/t25.rs)。第二轮故意触发异常以演示故障退出，默认 panic hook 会输出注入信息。
