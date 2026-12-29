# RS-T9 Linux 系统适配交付

**READY，提交架构审核。** 范围限于 Platform Linux Access。RS-T10 未启动。实现提交 [fc406d0](https://github.com/68593018/Gemini-NOS-RS/commit/fc406d0d3bb16643c8f7e23643ef03d5af776360) 的[双原生架构 CI 52414300703](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52414300703) 通过。归档提交的哈希、Run ID 和远端一致性见最终交付消息。

- [设计及完整 API](RS-T9-design.md)覆盖接口、IPv4 地址与单路径路由、组播事件、转发开关。按需各一个请求和订阅 socket，内部 Task 为零。没有组装 NOS 网络业务。
- [依赖审核](RS-T9-dependency-report.md)记录新增一个可选直接依赖，锁文件新增 28 个外部包。默认 Platform 生产依赖图无 Netlink。
- [验收矩阵](RS-T9-verification.md)和[原始证据](evidence/RS-T9/)记录原 79 项完整保留，全特性 84 项，双架构 Namespace 功能验证及可检测的事件丢失。
- [稳定性](RS-T9-stability-report.md)记录 ARM64 100 对连接和 300 秒内 38,742 次成功写操作，FD 及线程数量恢复，RSS 净增加 16 KiB。
- 按物理行含注释和空行，linux 目录生产文件 609 行，lib.rs 导出 3 行，合计 612 行。Rust 单测 70 行，Namespace 测试程序 291 行，合计 361 行。新增及扩展验证脚本 240 行，工作流增加 4 行。清单还包括 Cargo.lock、Platform Cargo.toml、README、软件架构和 Roadmap。
- 事件不保证无丢失，快照可能与事件重叠。路由修改前的所有权核对与内核写入非原子，需调用者协调并发写入。未解释的 ARM64 Data Core 性能差异留在 RS-T15。
