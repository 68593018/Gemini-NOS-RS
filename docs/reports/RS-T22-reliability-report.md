# RS-T22 可靠性与故障传播

隔离测试见 [faults.rs](../../tools/t22/faults.rs) 和 [原始日志](evidence/RS-T22/faults.log)。日志中的 Panic 来自故障注入。只在测试内捕获展开，检查后丢弃实例。没有清毒、重建、自动重启或忽略错误后继续服务。

| 注入点 | 数据和版本 | 观察结果 |
|---|---|---|
| 8 位模拟 Key，长度 9、/1 非零主机位、/7 缺失 bit_at(3) | 三种单写均为 0 行、版本 0 | Patricia 在 insert 前断言。锁中毒，记录槽 0，唤醒 1 |
| 同三种非法键置于批量第二项 | 第一项留下 1 行、版本 1，末项删除未执行 | 未执行整批发布，记录槽 0，唤醒 1。读版本、再写、重同步均为 Poisoned |
| 公共读取回调 Panic | 仍为版本 1 | 随后可读和订阅，读锁未中毒 |
| upsert_if_changed 的 PartialEq Panic | 比较发生于替换和版本推进之前 | 已挂起的 next 在 2 秒界限内返回 Poisoned，len 同样失败 |
| Writer Task 在锁外 Panic | 既有 1 行仍可读，无新发布 | JoinError 为 Panic，已确认的订阅返回 Closed |
| 两种 Task 异常后的相邻表和另一实例 | 分别成功写至版本 1 | 同名表互不串扰 |

shared.rs 的 commit 先获取写锁，发布发生在 apply_batch 循环结束后。展开时先释放数据锁，Batch 析构处理唤醒。subscription.rs 的 take 先尝试读锁，因此中毒优先于关闭与待处理键。测试通过只读检查被中毒的 guard 核对内部状态，外部 API 无此访问。原有 write_panic_wakes_waiters_and_invalidates_pending_changes 等用例补充覆盖。原子可见性不提供异常回滚。未对任意恶意 Drop 双重 Panic、进程 abort 或阻塞回调作存活保证。

## 输入边界

测试专用 Checked 枚举 0 到 9 的长度和全部 256 个地址值，构造器与 JSON try_from 共用规范性检查。长度优先的错误 Ord 在两个合法前缀上即可产生与 Trie 遍历顺序不符的反例。此类错误可能没有 Panic。它属于 Model 契约违背。Storage 在合法输入下自行破坏结构才属于内部缺陷，相关差分和节点不变量见 [nodes.log](evidence/RS-T22/nodes.log)。

上述模拟类型不属于业务 Model。真实 RIB/FIB Prefix 的构造、反序列化和全序验证为 NOT VERIFIED，留给 RS-T28。外部输入应在持锁前拒绝，禁止把断言当作输入验证。故障后停用受影响表并报告，恢复和生命周期策略需要架构裁决。
