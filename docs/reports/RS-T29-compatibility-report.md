# RS-T29 差分与兼容性

## 逐事件参考

固定初始种子见 full-replay.log 与 replay.log 的 SEED。crates/router/route/src/differential.rs 可直接重放。先把同一测试放入 aa117b2 的独立源码副本，使用未改动的 select::calculate 和 Manager，再在迁移后运行。两份记录的 SEED、EVENT 和 PASS 行逐字相同。每个 EVENT 记录本批配置键及操作和接口状态。测试在每批等待配置和接口版本都被消费，逐项断言如下。

* 完整候选集与 Query.statics 的决策一致，包括落选与解析失败原因。选路保留 Connected 优先、网关数字排序和原直连解析。
* 全量参考表与上一轮重建表的差集等于本批订阅键。无差异时版本与累计变化数不变。每个非空更新按键读取并重建，重建表、全量参考和 Query.all 完全一致。
* 快速订阅使用与 Forwarding 相同的公共读能力。慢订阅容量为 1，积压后要求 ResyncRequired 并全量重建。配置容量为 8，接口容量为 2，分别注入 20 个新键和 3 个接口更新。
* 前 16 步固定输入覆盖不可达候选恢复、备选胜出、重复提交、同键合并、歧义与更长直连、接口删除重建、直连与静态竞争。随后按种子生成 496 批配置及接口事件。第 511 步结束时版本 847，候选 163，优选 33。迁移后全量与增量共享前缀比较函数，原版日志用于交叉检查。

## Linux 与 Forwarding

复用 tools/t28/lab.py 和 diff.py。原版 A.diff 与增量版 B.diff 每个检查点分别比较完整 RIB、已确认 FIB、Forwarding 观察到的 RIB 版本、失败列表与 Linux main 表。CLI 行保持原顺序，仅归一化临时 ifindex 数字，内核行按文本排序。14 个检查点逐项通过，见 diff.log。

|阶段|动作及核对|
|---|---|
|lan、link12、initial|分步建立两条直连和首条静态路由，双向连通|
|add、delete、restore|增删及恢复单前缀|
|down、up|撤销及恢复依赖该链路的静态路由|
|secondary、modify、revert|增加第二网段，事务替换网关并切回|
|foreign、failed、recovered|外部低 metric 路由被保留，删除内核直连触发失败，恢复后确认，退出再次检查外部条目|

内存重放不启动 Linux 或 Forwarding。真实内核检查限于上述确定性事件和产品回归，不能外推为 512 批随机事件均做过内核注入。异步恢复期允许 RIB 与 FIB 暂时不同。未改变协议 242 的所有权和内核确认规则。
