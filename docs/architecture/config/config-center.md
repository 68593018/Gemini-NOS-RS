# Config Center 的版本与生命周期

业务用 TableSpec 标识强类型配置表，自选符合 Storage 契约的后端。配置目录在 freeze 或 startup 时冻结。只有 ConfigCenter 持有写能力，ConfigTable 提供受实例锁保护的读、编辑和订阅入口。业务模型须有值语义，Key 的相等、哈希与存储索引一致，Entry 的 PartialEq 应覆盖所有配置语义。校验、克隆、比较、序列化和访问回调必须同步、无阻塞、无副作用，不得重入。

## 事务顺序

1. 会话 Candidate 按 Key 保留首次编辑时的 Original 和最后的 Desired。提交在实例写锁内逐项对照当前 Running，先排除幂等项，再检查冲突。跨表校验只读候选叠加后的最终视图。
2. 有效计划预留 Undo 位置及可选历史空间。Data Core 的 upsert 或 remove 返回真实旧值。普通失败按写入逆序恢复，成功才推进统一版本，把旧值移交历史并登记各表订阅。等待者在释放事务锁后被唤醒。
3. 同一读锁内可同时查询 Running、版本和历史元数据。订阅批次可合并或要求 Resync。每张表的跟踪进度独立，跨表读取用 with_running。不可恢复异常封闭实例，唤醒所有等待者。Data Core 的内部版本包含试写和补偿，不用于配置历史或通知。
4. 历史仅保留连续后缀。rollback 在写锁内从最新记录向目标折叠反向增量，使用同一个 execute。版本只增，现存 Candidate 保持逐 Key 冲突语义。

## 持久化边界

配置表全部选择 register_persistent 才能 Save。显式 Save 先取实例 Save 互斥锁，再取事务读锁完成序列化。释放读锁后计算 CRC 并原子替换文件。每个目标路径由一个实例独占。startup 消耗构建器，在空存储上绑定校验规则并恢复。校验成功前禁止通过表句柄读或订阅。恢复文件版本后从空历史开始，订阅者首次执行完整同步。

旧 Config<C> 的 watch 快照、旧格式和现有产品路径仍可使用。参见[使用指南](../../user-guide/config-center.md)和[RS-T26 设计](../../reports/RS-T26-design.md)。
