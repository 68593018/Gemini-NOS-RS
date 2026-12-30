# RS-T30 稳定性基线

R1 仍处于 Netlink 操作安全检查。没有进行修改后冷启、故障恢复、长稳或并发验证。自身回声、队列积压、首次 Ready 过早和重复恢复均待验证，不以简化 ACK 推断 ENOBUFS 已解决。

[冷启动记录](evidence/RS-T30/cold.csv) 覆盖 20 次万路由 R1 独立进程启动，沿用同一套私有拓扑和 Startup，两名 Worker，诊断副本。每轮核对两次 Ready、内核协议 242 行数、FIB 行数与最后 RIB 版本。checked_us 包含外部命令和核对耗时，不能视为此后永久稳定的保证。

20 轮均在 Forwarding 首次 Ready 后记录 Lost 和 ENOBUFS，共 21 次 Forwarding ENOBUFS。第 9 轮 Interface 恢复 1 次、RIB 发布 3 批、Forwarding ENOBUFS 2 次，首次产品 FIB 为 534.146 ms，核对完成 588.069 ms，均为本组最大值。其余每轮 Interface 恢复 0 次，RIB 发布 1 批。fw_rib_scans 统计进入完整 RIB 读取的次数，包含失步、状态唤醒和重复协调，不等于独立失步次数。启动里程碑与 Manager 的 Ready 通知是不同观察点。

未复现 887.739 ms 极值，重复恢复风险保留。无修改后 20 轮、双模式长稳、百次启停及退出任务清零验证。不能用 RS-T29 历史长稳替代。
