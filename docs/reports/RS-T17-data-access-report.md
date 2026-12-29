# RS-T17 公共数据访问验收

[实现](../../prototypes/rs-t17/platform/src/data.rs) · [订阅内核](../../prototypes/rs-t17/platform/src/core.rs) · [测试](../../prototypes/rs-t17/platform/tests/public.rs) · [输出](../../prototypes/rs-t17/evidence/workspace.log)

10 项集成测试和 10 个编译反例通过。实例目录只保存只读能力、类型、表名及需求。Prepare 消费注册状态，Reader 在 Start 缓存。跨实例请求、重复表、缺表、同名异型及能力不匹配均被拒绝。目录释放后，已有 Reader 仍能读取。私有 Map 留在业务内部。

唯一 Writer 不可 Clone，Reader 无写接口且无法转为 Writer，目录不能重新签发写权。开放读取及订阅以可信实例为前提，未引入 ACL。模型作者仍需控制 Entry 的内部可变性。

HashMap 与 Tree 支持同一 TableSpec，Ordered 仅对 BTreeMap 签发。分页以排除 LastKey 的 range 定位，限制投影数量，删除游标不影响后继。不同页间可能变化。借用可处理不可 Clone 的 Entry，引用不能逸出锁或跨 await。回调不得阻塞或重入，靠调用方遵守。Prefix 仅检查接口与能力约束。

原型复用 M1 公开类型，独立实现单次写入及与后端解耦的 Subscription。溢出持续要求 Resync，快照与确认在同一读锁内完成。取消等待不消费变化。Writer 退出后先排空变化再报告 Closed。300 轮差分试验核对生产 M1 的增删、版本、键、快照与关闭状态。并发试验覆盖 20,000 次写入。未覆盖生产批量写入和完整故障恢复。
