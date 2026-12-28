# RS-T2 公共数据共享访问及所有权管理

## 组装与授权

Product 或其他组装代码通过 `share_table(table)` 消费一张已建好的表，将唯一 WriteHandle 移交给写入业务，将 ReadHandle 的克隆分别注入消费者。以下示例中，写者只保留写权限，需要查询时可同时注入读句柄。

```rust
let (mut writer, reader) = share_table(table);
let observer = reader.clone();
writer.insert(key, entry)?;
let count = observer.len()?;
```

示意代码省略具体模型与错误转换。可执行示例见 [share_table](../../../crates/platform/src/data/shared.rs)。

```text
WriteHandle ──┐
ReadHandle A ─┼── Arc ── RwLock ── Table<S, B> ── B
ReadHandle B ─┘
```

每次调用独立分配一个共享对象和一把表锁。构造只移动 Table，保留内容。读者的手写 Clone 只增加 Arc 强引用计数，不要求 S、B、Key 或 Entry 实现 Clone。句柄字段、锁、守卫和后端均不公开。未共享的 Table 保持原有接口和开销。

## 读写与类型边界

- `ReadHandle<S, B>` 提供 with_entry、contains、len、is_empty。with_entry 在读锁内同步执行一次回调，存在时传 Some(&Entry)，否则传 None。回调输出类型独立于临时借用期，可提取字段，不能带出借用表项。锁在本次方法返回前释放。各次查询分别加锁，不构成跨调用快照。
- 回调禁止长时间阻塞、等待异步操作或重入同一表。即使再次读也可能因排队写者发生死锁。交叉访问多张表前应先结束当前回调。此约束由调用者遵守，类型系统只约束借用范围。当前不提供遍历、全表拷贝或锁外快照接口。
- `WriteHandle<S, B>` 没有 Clone、公开构造器或从读者提升的路径。insert、update、upsert、remove 均要求 &mut self。写者可移动到另一线程，原绑定随即失效。共享引用即使能跨线程也无法调用写方法。业务可自行串行调度同一个写者，表层不创建任务。
- 两类句柄由编译器推导 Send、Sync。当 Table<S, B> 同时为 Send + Sync 时，两类句柄均可跨线程移动和共享。单线程使用不强加这些约束。默认后端为标准 HashMap，泛型后端只要求 Storage 的关联类型与规格匹配。测试用非 Hash 键的单槽后端验证替换能力。
- 权限仅保护表 API。业务模型和自定义存储必须维护自身不变量，不可利用内部可变性或外部别名绕过此路径。表级授权不会验证某个键的业务归属。

## 临界区与错误

每个写方法仅获取一次独占锁，在守卫存活期间调用完整的 RS-T1 Table 方法。insert 和 update 的条件检查与修改之间不释放锁，保留双查询。允许并行读取，写入排斥同一表的其他访问。不同实例即使规格相同也使用不同锁。标准 RwLock 的调度策略由系统决定，不保证严格公平、无饥饿或实时延迟。

| 场景 | 调用方可观察结果 |
|---|---|
| 重复新增、缺失更新 | SharedWriteError::Rejected 包装原 WriteError，退还 Entry，原状态不变 |
| 正常新增、更新 | Ok(())，更新在写锁内释放旧值 |
| upsert、remove | Ok(Some(旧值)) 或 Ok(None)，沿用原表语义 |
| 写锁中 panic 并展开 | panic 向上传播，可能已经修改数据。锁中毒后所有读、upsert、remove 返回 Err(Poisoned)，insert、update 返回 Err(SharedWriteError::Poisoned) |
| 读回调 panic 并展开 | 释放读锁并传播 panic，不导致标准读写锁中毒 |

中毒后不执行读回调、不返回守卫、不清除中毒标志、不自动修复。获取锁失败时按值传入的键和值会释放。调用者须将该实例视为不可用。键的哈希、比较、后端操作与旧值析构可能在持锁期间运行，同样应短小、避免重入。中毒并非事务回滚或通用故障检测机制。

## 生命周期与后续边界

释放一个读者只减少一次引用。写者移动不增加授权，写者释放后，健康表上的既有读者可继续查询最后状态，无法重新产生写者。最后一个句柄释放时表及仍持有的条目随之销毁，其他实例不受影响。业务应避免让表项持有指回本表的强引用而形成环。

RS-T3 可评审成功写入与变化集合、订阅者失步的关系。RS-T4 再讨论批量可见性、争用及并发优化。本阶段没有通知、版本、批量事务或恢复机制，10 万条数据用例只验证正确性。
