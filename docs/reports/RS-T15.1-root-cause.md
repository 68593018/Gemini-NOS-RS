# RS-T15.1 V35 根因

**Join 完成通知早于调度器释放任务。** 旧 Product 在最后一个 Join 返回后立即读 num_alive_tasks。多线程时主线程可与仍在执行完成路径的 Worker 并行，即使只有一个 Worker 也会发生。CurrentThread 中两者串行，通常看不到该窗口。

## 可复现证据

1. `python3 scripts/perf_build.py runtime` 从冻结的 365667d 构建 T15 实验版。执行 `sudo python3 -Bu scripts/runtime_repro.py`，每轮全新进程、空 Startup、show version、SIGTERM。[原始日志](evidence/RS-T15.1/repro.log) 中 100 轮有 24 次非零，四项 stopped 齐全。没有 Save 或 Startup 文件读任务。该脚本专用于旧版，要求至少一次复现。
2. 锁定的 [Tokio 1.55.1 Harness::complete](https://docs.rs/tokio/1.55.1/src/tokio/runtime/task/harness.rs.html#339-375) 第 339 行置 COMPLETE，第 353 行 wake_join，第 375 行才 release。JoinHandle 可消费返回值的时刻与 Runtime 的活跃任务计数降为零有先后之分。计数反映采样当时调度器仍持有的任务。
3. [确定性测试](../../products/router/src/main.rs) 用安全的 Wake 和两次 Barrier 将 Worker 留在唤醒路径。另一个线程已成功 Join，计数仍恰为 1，放行后归零。这个最小案例没有 Session、Netlink、磁盘或业务任务。[反例测试](evidence/RS-T15.1/unit.log) 保留 pending 任务，排空返回错误，随后显式取消和 Join 才通过。测试日志中该次 remaining_tasks=1 是预期的负例。

## 逐项排除与修复

|对象|检查与裁决|
|---|---|
|Stop 与任务|oneshot.send 仅发请求。四次等待分别检查外层 JoinError 和业务 Result，失败不会被后续成功覆盖。最后的 Interface 同样必须完成。|
|Management|[Server](../../crates/management/src/server.rs) 持有 JoinSet，正常 Stop 后 shutdown 取消并收齐会话，Endpoint Drop 校验 inode 后移除 UDS。accept 异常返回时 JoinSet Drop 请求取消，Manager 错误仍使进程失败。|
|阻塞操作|[磁盘调用](../../crates/management/src/cli/config.rs) 的 spawn_blocking 一旦开始，取消会话可能使 JoinHandle 脱离。异步活跃计数不能证明磁盘调用结束。保留同步 Drop，不用 shutdown_background。销毁返回后才记录 runtime_shutdown=complete。|
|Netlink|[Linux Access](../../crates/platform/src/linux/connection.rs) 直接持有 TokioSocket，没有独立接收任务。核对运行中四个 socket 及网络命名空间，收尾核对路由、进程、UDS 和命名空间释放。|
|任务计数|所有 Join 返回后在 Runtime 尚存时采集 post_join_tasks。仅在非零时 yield_now 并重新采样，超时仍非零则报告失败。没有固定等待、取消未知任务或销毁后取零。正常 Drop 之后再检查进程退出状态。|

因此 V35 有独立可复现的统计时序原因。对每个新进程仍须逐项验证，不能据此豁免真实未完成任务。旧日志没有任务 ID，不能反推出每一次历史采样的具体任务身份。
