# Config Center 专项关闭记录

**CLOSED WITH KNOWN LIMITATIONS**

RS-T27 正式审核结论为 CONDITIONAL READY。审定版本为 aa357ea622226428526f5c94fc42387854f57d43，[分支 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52725780088) 与 [快进后的 main CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52742108752) 分别核实。此次关闭适用于 RS-T23 至 RS-T27 的配置专项，遗留事项均保持开放。

原始材料保留在 [RS-T27 限制全文](RS-T27-known-limitations.md)、[专项报告](RS-T27-config-center-final-report.md)、[性能报告](RS-T27-performance-report.md)及[原始证据](evidence/RS-T27/)。这些文件以审定提交为准，历史报告中等待审核的表述反映当时状态。

## 遗留事项

正式审核条目的编号原文未随仓库提供。保留 CFG-L1、CFG-L2、CFG-L3、CFG-L4、CFG-L5、CFG-L6、CFG-L7、CFG-L8 全部编号，逐号对应关系待核。以下按原始报告主题整理，不重编审定编号。

* 事务保证配置原子发布。跨业务应用有时间差，内核故障、设备缺失和所有权冲突需查实际状态。
* 冲突以首次编辑捕获的键值判定，幂等与恢复原值不形成冲突。历史按笔数和键次计费，不能保证固定字节数。超预算事务产生回滚边界。
* 百万档 Begin 28.7 ns、单键 Commit 9.32 µs。全量显示、保存编码和 Resync 占读锁。保存总计 3.26 秒，编码 1.27 秒，写者最高约 1.10 秒。Resync 写者约 47.67 至 63.62 ms。
* 百万档 Startup 4.68 秒，原实例仍在时进程峰值中位数约 844 MiB。持久化只恢复已保存配置和版本，历史不跨重启。
* 产品上限为 1024 个接口和 16384 条静态路由。万路由新增至内核确认约 181 ms，冷启动至 FIB 约 470 ms。Route、Forwarding 与 Interface 全量处理的限制仍在。
* Save 断连后仍可能执行。DirectorySync 结果不确定，转换需要可信目录与硬链接。真实断电、硬件损坏、在线导入与跨实例同步未验证。
* 共享主机调度、分配器、页缓存及诊断日志影响测量。x86_64 仅代表性性能抽测。
* 声明式 CLI、自动装配、运行态增量处理及更细的性能治理仍属于后续专项。RS-T28 的索引改动不构成上述事项的关闭条件。
