# RS-T24 事务验证

[自动化测试日志](evidence/RS-T24/tests.log) · [作用域编译检查](evidence/RS-T24/doc.log) · [故障用例](../../crates/platform/src/config/tables/transaction/tests.rs)

## 正常路径

|用例|实际断言|
|---|---|
|mutations_conflict_idempotence_aba|新增竞争、修改竞争、删除竞争均返回 Conflict。相同目标、删除已删项、空事务和恢复原值不推进版本。混合提交仅写一键。A → B → A 后原 Candidate 仍可提交。版本上限拒绝实际变化|
|parallel_writers|两个线程在屏障后提交。不同键均成功并推进两次，同键不同目标只有一个成功，同目标只实际写一次|
|validation_retry_and_final_view|单独新增悬空绑定失败，补充端口后仍检查保留值和模型复验。修复同一 Candidate 后一次写三键。仍有引用时删除端口失败，合并删除成功。未编辑关联键使用最新 Running|
|exact_idempotent_view_and_preimage|自定义相等关系忽略附加字段。部分幂等事务校验读取真实保留值，失败撤销还原此前存储的完整字段|
|lock_order_and_reentry|读作用域内发起提交、重新进入缓存表、嵌套单表借用和首次编辑均拒绝。跨实例表被拒绝|
|independent_centers_and_read_scope|读锁持有期间同实例写锁不可得，另一实例可提交，读视图前后仍为同一代次|

## 确定性交错与撤销

barrier_atomic_reads 让三个表的同一键从代次 1 变到 2。测试线程在写入第一项后暂停，
验证实例锁无法取得共享访问，随后同步启动四条读取路径，分别是跨表视图、缓存表、
Candidate 回退和首次编辑。在成功路径上均得到代次 2、统一版本 1。
失败路径分别在第 1、2、3 张表修改后停下并触发恢复，读方最终均得到代次 1、统一版本 0。
通过将首次编辑恢复到预期值并检查增量为空，核对其 Original。

undo_and_retry 覆盖写前及写后 1、2、3、5 次的错误，混合原有行删除和新行插入。
每次记录的正向和逆向写次数相同，失败后三表、三个键与版本均恢复。
保留的五项 Candidate 再次提交成功，统一版本由零变为一。
bounded_transaction 采用没有 Clone 实现的计数 Storage，初始化遍历单独归零。
在四档规模，一次首次编辑只点查一次，提交含关联校验点查两次、写入一次；
撤销组点查两次、修改两次，所有路径遍历次数均为零。

## 不可信状态

|注入|结果|后续行为|
|---|---|---|
|撤销前错误|UndoFailed，内部一张表推进而统一版本未推进|整个实例隔离|
|Storage 写入后 Panic|Panicked，单表和配置锁中毒，统一版本仍为零|拒绝继续访问|
|预先中毒的单表锁|Poisoned，统一版本不变|拒绝继续访问|
|配置锁单独中毒|Unavailable|缓存表与后续提交均被拒绝|
|Storage 读取 Panic|Panicked|已持有的本地命中与缓存表均拒绝后续访问|

故障测试直接检查内部版本仅为核对断言，未将中毒数据作为可用配置返回。
每组隔离检查还验证另一配置中心可独立提交、普通运行表仍可读写。
预期 Panic 由测试或配置边界捕获，日志保留 Panic hook 输出。
