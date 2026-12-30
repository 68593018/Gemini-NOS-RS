# RS-T26 用户回滚

rollback(target) 取得实例写锁后计算 current 与 target 的差。目标在未来或超过连续记录数，返回 HistoryUnavailable。目标等于当前版本时，返回 changed 为零的 CommitResult。参数只解释为接收实例的本地版本号。

从最新记录向前读取恰好这个差值对应的记录。每张表使用自己的强类型 HashMap，首次遇到 Key 时用最新 After 作为期望值。向前折叠时覆盖 Desired，最后留下最早 Before。连续修改 10→20→30→40 只形成 40→10。净变化为空时走已有幂等路径。相等关系遵循业务 PartialEq，业务必须把有配置意义的字段纳入相等关系。

反向 Candidate 直接交给已有 execute。冲突、字段校验、跨表最终视图、Apply、Undo、历史与增量订阅均复用原引擎。多版本回滚最多发布一次，新版本等于原 current 加一。历史上已有的版本号不变，仍受正常淘汰限制。其他会话的 Candidate 不受主动修改，之后按各自 Original 和 Desired 重新判断。

令 H 为区间有效变化总数，U 为不同表键对数量。反向折叠平均 O(H)，额外空间 O(U)，再加一次正常事务的点查和写入、规则、订阅及淘汰成本。BTreeMap 点操作随表规模对数增长，HashMap 平均常数。没有对 Running 做全表复制、扫描或 JSON 处理。百万行计数后端覆盖三次修改和一次合并回滚。linearized_inverse 用屏障停在第二笔写入后，验证读锁不可获得，竞争提交只能在回滚后重新判断冲突。
