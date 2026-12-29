# RS-T13 Management 与 CLI 交付

**CONDITIONAL READY，提交架构审核。** [实现 0cf6a14](https://github.com/68593018/Gemini-NOS-RS/commit/0cf6a14743c8bd7115614e48f38c952aca0a2b74) 已通过[双原生 CI 52428909640](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52428909640)。[日志摘录](evidence/RS-T13/ci.log)记录 ARM64 作业 162183201593 和 x86_64 作业 162183201927。归档提交的最终 SHA 及 CI 在交付消息复核。未启动 RS-T14。

- [设计](RS-T13-design.md)说明外部 nos-cli、UDS 会话、配置事务与直接 Query。接口与静态路由共享一个 Candidate 和一次提交。每会话独立编辑，冲突拒绝。回滚保留一份前态，Save 只写 Running。
- [CLI 参考](../user-guide/cli-reference.md)列出全部语法、会话模式、回滚版本及退出码。客户端可独立构建，无 Network、Model、Platform、Netlink 依赖。
- [V1～V48 验收](RS-T13-verification.md)及[证据目录](evidence/RS-T13/)含默认 79 项、全特性 99 项及分特性验证。三个空配置实例经 CLI 配置后 RIB 和 FIB 各为 3/4/3 项。双向 Ping、双向 65536 字节 TCP、删路由、端口关闭恢复、回滚、外部 Conflict、客户端中断和管理停止期间转发均有实测。
- [性能与稳定性](RS-T13-stability-report.md)区分独立进程、持久 UDS、业务读取和格式化。10000 项 FIB 查询 P50 为 25.708 ms，批量 Commit 返回 2.235 ms，检查到实际 FIB 用时 482.949 ms。
- [变更统计](evidence/RS-T13/inventory.log)按 f9854c6 至实现提交的物理行，计入注释、空行，测试区从测试说明或 cfg(test) 起算。Rust 生产增加 931、删除 2，测试增加 231（含集成 140）。脚本增加 589、删除 3，CI 增加 5。Management 增加 client、server、interface、route、forwarding，Model 新增运行配置组合特性。Cargo.lock 仅更新依赖边，包和版本保持不变。
- 已知边界为单管理写入口、单步进程内回滚、可信本地目录、同步大表格式化及独立查询之间的最终一致性。安装拒绝和撤回错误用业务报告验证展示，真实内核双故障通过 CLI 的端到端注入未执行。长期性能遗留仍归 RS-T15。
