# RS-T25 配置订阅接口及验证

## 业务接口

|接口|约定|
|---|---|
|`ConfigTable<S>::subscribe(NonZeroUsize)`|返回 `Result<ConfigSubscription<S>, ConfigError>`。实例和表由句柄固定，容量按去重后的 Key 计。|
|`ConfigSubscription<S>::next(&mut self).await`|返回 `Result<SubscriptionUpdate<S::Key>, ConfigError>`，复用 Data Core 更新枚举。尚未就绪时可取消。|
|`resync(&mut self, visit)`|回调接收借用 Key 和 Entry，返回 `Result<(), ConfigError>`。完整成功后返回统一版本。|
|释放订阅|Drop 从当前实例的该表注销。无显式后台任务、轮询或取消命令。|

[示例](../../crates/platform/examples/t25.rs) 在业务自己的 CurrentThread runtime 创建一个消费任务。初始同步版本 0，新建后收到 1，两次同键修改合并到 3，删除后收到 4，容量 1 下两个不同键触发版本 6 的重同步。两次运行分别以 Closed 和 Unavailable 退出。见 [example.log](evidence/RS-T25/example.log)。示例第二次运行刻意触发 validator panic，捕获后验证故障传播。

## 进度与恢复

- 初始、超限和预留失败状态都持续指示 ResyncRequired，期间无需保存增量。正常批中 Key 的顺序无意义，新增后删除仍保留该 Key。版本是最后一次影响该表的事务进度。
- next 返回 Changes 时已经转移该批，不另设确认窗口。业务任务拿到后若主动放弃处理，需重新同步。取批之后的 Commit 会进入下一批。同一事务涉及多个表时共享统一版本，各订阅仍可独立合并。
- 订阅创建、取批、重同步与事务写入由同一实例读写锁排序。消费之后读取更新版本合法。多个相关查询使用一次 with_running，见[使用指南](../user-guide/data-core.md#rs-t25-配置变化订阅)。
- 正常关闭先处理待同步状态或剩余增量，再返回 Closed。终止性故障使等待者返回 Unavailable，触发故障的调用者可能收到更具体的错误。回调主动返回错误不会确认扫描，回调 panic 按现有隔离语义处理。

## 检查位置

[编译探针](evidence/RS-T25/api.log) 包含合法对照和八个负例，覆盖错误 Key、私有访问、底层订阅转换、同时等待和异步访问。配置专项[测试日志](evidence/RS-T25/tests.log) 中，effective_only 检查混合幂等与失败路径，no_spurious_wake 用自定义 Waker 计数检查误唤醒，parked_faults 在等待挂起后注入故障，racing_snapshot 用屏障验证扫描和确认的锁边界，concurrent_registration_and_take 并发写入并比较最终缓存。trie 使用合成前缀做兼容性检查。million_incremental 只在初始同步后清零扫描计数，断言百万行单键提交和取批触发零次扫描、一次写入。

## 代码范围

以 65b520b 为基线，生产路径所在三个文件 tables.rs、tables/subscription.rs 和 tables/transaction.rs 合计新增 255 行、删除 11 行，净增 244 行，含注释及事务中仅测试构建启用的登记计时。独立 probe.rs、tests.rs、示例与工具另计。无 Cargo 变更、unsafe、Data Core 修改、业务迁移或平台任务。详见 [diff 计数](evidence/RS-T25/code-stat.txt)。
