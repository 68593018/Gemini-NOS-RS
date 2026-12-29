# RS-T14 Router 产品交付

**CONDITIONAL READY，提交架构审核。** 本次仅集成 Router。三个正式进程在五个 Linux Namespace 内由独立 nos-cli 配置。Save、正常停止及同环境冷启动后，RIB、FIB、Linux 路径重新一致，两个方向的 Ping 及各 65,536 字节 TCP 内容均验证通过。条件来自历史资源所有权和异常重启的已知限制。

- [设计与源码](RS-T14-design.md) · [部署指南](../user-guide/router.md) · [CLI 参考](../user-guide/cli-reference.md)
- [V1～V50](RS-T14-verification.md) · [资源与冷启动](RS-T14-stability-report.md) · [证据](evidence/RS-T14/)

## 实际操作和结果

产品用同一 Config Center 恢复 Running，并将接口和路由配置分别投影。Interface 写接口表，Route 读取实际接口状态生成 RIB，Forwarding 经 Linux Access 安装并核实 FIB。Management 直接调用各业务 Query。正常退出按 Management、Forwarding、Route、Interface 顺序等待。没有增加内部 IPC 或调度框架。

[原始操作记录](evidence/RS-T14/functional.log)包含三节点完整命令和输出。R1 先在同一 Candidate 中设置 lan 192.168.1.1/24、link12 10.0.12.1/30 和 ip route 192.168.3.0/24 10.0.12.2。Abort 后内核仍空，Commit 后三个节点各确认 3、4、3 条。过期会话返回 Conflict。关闭 link12 或删除静态会中断双向 Ping，恢复后再通。R1 在 Candidate 删除未提交时执行 Save，保存 Running 7。随后提交删除至 8 而未保存。正常重启从文件恢复到 7，R2、R3 各恢复到 1，无 CLI 回放。

损坏文件与非法值阻止启动。FD 不足引起部分启动失败后剩余任务为 0。正常启动后沿用的历史地址在配置删除时仍保留。SIGKILL 留下 Socket、地址和路由，原路径重启被拒。测试隔离已确认的死实例端点后，旧静态仍受保护，出现 Conflict。需人工核实，M3 再考虑持久化所有权。

## 变更与回归

相对 0f22a074d354b7bd6563e91b199de376bc0da3d0，[实现提交 d5a02d8](https://github.com/68593018/Gemini-NOS-RS/commit/d5a02d8e90ece41a0ef6fe37845491944303963c) 的生产 Rust 增 409 行、删 8 行。测试 Rust 增 1 行，保留原身份测试并改用 --version，普通启动已改为常驻。脚本增 611 行、删 5 行，CI 增 2 行。详见[增量与锁文件](evidence/RS-T14/inventory.log)。未新增直接第三方包，使用已有 Tokio 的 signal 特性处理 Unix 信号，锁文件新增 signal-hook-registry 1.4.9 和 errno 0.3.15。仅 Router 产品主动选配全部业务，保留六成员和业务域后续拆分要求。

[实现 CI 52432109217](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52432109217) 两项原生任务均通过。默认和全特性 Debug、Release 各 99 项通过，基线测试逐名保留。工作流分别执行历史回归和正式产品集成。最终文档提交的不可变 SHA 和对应 Actions Run 在交付回执列出，可从 [main 工作流](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml?query=branch%3Amain) 按 SHA 核对。

## 限制

ARM64 50 轮重启和 300.149 秒混合运行通过。10,000 条静态冷启动约 621 ms 观察到 FIB 确认，仅为一次实测。x86_64 只做功能回归。保留 RS-T8～T13 所有历史报告和限制，包括 Data Core 多读者长尾、接口扫描、全量计算及内核查询、CLI 同步大表格式化和容量、真实内核失败展示覆盖、历史资源归属和更长稳定性。未启动 RS-T15 或后续任务。
