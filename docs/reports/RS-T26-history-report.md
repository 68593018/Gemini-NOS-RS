# RS-T26 增量历史

State 的 VecDeque 保存从最早可达目标的下一个版本到 current 的连续记录。CommitRecord 由 CommitInfo 与类型擦除的表变化向量组成。CommitInfo 含版本、SystemTime、有效 Key 数和受影响表数。排序依据统一版本，系统时钟调整不改变顺序。表的具体 Images<S> 保留类型身份、共享 Reader 和构造反向计划的函数指针。每行持有 Key 以及 Before 和 After 两个 Option<Entry>。Reader 共享同一个存储，没有历史表快照或对 Boundary 的强引用环。

|动作|Before|After|
|---|---|---|
|新增|None|新值|
|修改|Writer 实际替换的值|新值|
|删除|Writer 实际移除的值|None|

仅为非空的有效计划预留队列、变化向量和行空间。Apply 前克隆 Key 和最终 Desired，Apply 成功后从 Undo 行移交 Before。值模型要求 Clone 保持内容。空事务、幂等项、冲突、校验失败及已补偿的失败事务不入队。公开接口测试 actual_preimage_and_rule_recheck 使用相等但附加字段不同的 Original 与实际旧值，校验回滚恢复的是后者。

## 容量

默认关闭。records 或 keys 为零时不留历史。其余情况下按最早事务先淘汰，直到新事务同时满足两项上限。单笔 Key 数超限或队列 try_reserve 失败，正常提交成功后清空先前后缀。失败事务保留原后缀。之后可以回到缺口对应的状态，无法跨过缺口。current 减记录数即最早可达目标。重启也形成连续性边界。

常驻空间量级为 O(记录数 + 受影响表批数 + 累计变化数)，另加 Key、Entry 拥有的堆对象。容量控制逻辑数量，VecDeque 会保留已分配的槽位。临时内存还包括本次计划、Undo 下标和最多一个合格事务的历史草稿。淘汰会同步释放旧值，成本随淘汰规模变化。10,000 次替换 4 KiB 对象的弱引用测试逐次检查两条历史之外的旧对象已释放，并在实例销毁后检查剩余对象。RSS 可受分配器保留影响。

查询示例见 [t26.rs](../../crates/platform/examples/t26.rs)。同一 with_running 内读取历史范围、记录摘要和配置即可获得同一提交边界。对外没有裸历史对象或任意跨实例应用入口。
