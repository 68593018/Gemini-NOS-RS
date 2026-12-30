# RS-T24 强类型配置事务设计

## 一致性边界

每个冻结实例创建一个 Boundary，内含 RwLock<State>、不可用标志。State 保存统一版本和按规格擦除类型的唯一 Writer。
ConfigTable 和 Candidate 以同一个 Arc 标识实例。配置中心以外没有 Writer、底层 Reader 或订阅入口。
Operational Data Core 不获取配置锁。Data Core、Storage、Runtime、Product 均沿用原机制。

普通 ConfigTable 借用、首次编辑读取 Original 和未命中回退都经 Boundary::read。
Candidate 命中本地 Desired（含删除标记）只检查实例及可用性。普通两次查询可以看到两个不同版本。
with_running 回调在同一个共享锁内读版本和任意多个已绑定表，内部 lookup 直接取单表锁。
顺序固定为实例锁再到单表锁，每次最多一个 Data Core 锁。引用不能随返回值或 Future 逸出。
线程局部作用域拒绝嵌套进入配置锁，包括从回调调用另一个中心；视图内部也拒绝在借用回调中再次取表锁。
回调、校验、相等比较及 Clone/Drop 均按进程内可信代码处理，必须同步、短小、无 I/O、无阻塞和重入。
类型系统不能阻止恶意回调等待其他线程。临界区中的 Barrier 仅用于测试。

## 提交、校验及冲突

commit(&mut Candidate) 比对实例后取得排他锁。逐个访问本次触及的表，使用注册时生成的类型专用函数恢复
Bucket 的具体类型，借用缓存 Reader 点查 Current。若 Current 等于 Desired 就跳过；
否则必须等于 Original，任一冲突拒绝整个事务。版本变化不使无关键冲突。
按值接受 ABA，无每键版本。模型 Check 对生效项复验，冲突与模型错误的首次返回顺序不作保证。
空计划直接返回当前版本。实际变化时使用 checked_add 检查下一版本，溢出在写前拒绝。

业务方独占初始化 ConfigCenter 时用 add_validator 注册闭包，首次有效提交后拒绝追加。
闭包可捕获绑定的 ConfigTable，使用 Validation::changed 按实际变化键做单表或跨表约束检查。
Validation::with_entry 先查有效计划。整表幂等项走 Running；部分幂等时对命中键额外点查，比较后返回真正保留的 Current 或生效的 Desired。没有本地修改时点查当前 Running。
所有业务规则都在首次写入前执行，不依赖表写入次序。测试的端口与绑定共享关联键，两端变更均检查，
因此删除端口也能触发引用检查。真实多对一关系可能需要由模型维护反向索引。
不引入运行状态约束、业务模型依赖或动态规则解释器。

提交成功清空增量，复用空 Candidate 不会重放。失败保留全部增量，校验失败可补齐后重试。
冲突时需显式撤销对应增量并基于最新 Running 重新编辑；中心不会替用户重置 Original。
初始版本为零，仅有实际变更的成功事务加一。底层单表计数独立，失败撤销也可能增加底层版本。

## Undo、异常与通知边界

首次修改前为每个有效键准备有类型的 Row，借用 Key 和 Desired，已核验 Original 对应 Current，
预留旧值槽以及完整的逆序日志容量。写入时把 upsert/remove 返回的真实旧值移动到槽中，
确保保留比较时可能被忽略的字段。逆序日志仅记录执行成功的表序号和行序号。
正常失败在写锁内逆序还原，旧值为空则删除，否则复写，版本不推进。
正常 Storage 接口只返回旧值或 Poisoned，可恢复中途失败使用测试检查点触发同一撤销路径。
若锁中毒或 Undo 失败，则关闭该实例；发生展开式提交 Panic 时写锁中毒，外层捕获并关闭。
不清除中毒标志，无法确认恢复时禁止后续可信读取或提交，不保证任意 Panic 回滚。
事务内部撤销没有用户历史功能。已成功事务的历史恢复属于后续任务。

成功路径在写锁内最后更新版本。此时有效计划仍可枚举每个表及其键。
RS-T25 可在该点形成按统一版本排序的增量记录，锁外分发，Resync 通过同一实例读边界取得一致版本。
空计划、失败、撤销均不得发布。不拼接 Data Core 单表事件。当前没有通知队列、订阅或后台任务。

## 公开接口增量

|类型|接口|
|---|---|
|ConfigCenter|add_validator、with_running、commit|
|Running|version、with_entry|
|Validation|changed、with_entry|
|CommitResult|version、changed，后者为实际键数，零表示无变化|
|ConfigError 新分支|Reentrant、Conflict、VersionExhausted、Execution、UndoFailed、Panicked、Unavailable、AlreadyStarted|

复用 ForeignInstance、Invalid、Poisoned。Conflict 返回稳定表名，键按业务强类型留在 Candidate。
新增错误枚举分支可能要求调用者更新穷举匹配。单键路径成本随点查、实际值和验证范围变化；
多键计划和日志占用随有效变更增长。每个规则查询 changed 或命中增量时线性定位本次触及的计划表，未扫描 Running。

## 代码规模与兼容

相对 fdab5ba，生产文件 tables.rs 增 32 删 27，tables/transaction.rs 新增 452 行，
合计增 484 删 27，净增 457 行。包含注释、条件编译探针调用及内嵌文档测试，排除独立测试和脚本。
对外新增三个类型、七个方法和八个错误分支。原 Config<C>、Startup 和业务装配均未接入新事务。
旧的测试专用 Running 更新已改用正式 commit，不再直接取出 Writer。
