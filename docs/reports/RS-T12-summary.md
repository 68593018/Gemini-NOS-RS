# RS-T12 IPv4 Forwarding 交付

**CONDITIONAL READY，提交架构审核。** [实现 20149dd](https://github.com/68593018/Gemini-NOS-RS/commit/20149ddfef135e8b76458c5153ecf8b26704d47e) 已通过 [双原生 CI 52425682887](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52425682887)。[作业摘录](evidence/RS-T12/ci.log)含 SHA、架构、回归和真实转发证据。最终归档提交及其 CI 在交付消息核实。RS-T13 未启动。

- [设计及 API](RS-T12-design.md)记录从统一配置、Interface、Route 到 Forwarding 与 Linux 的数据流。只处理有效 RIB，实际回读后写 FibTable。协议 242、metric 4242 和当前实例记录共同约束所有权。调用方负责开关和生命周期。
- [V1～V50](RS-T12-verification.md)与[证据目录](evidence/RS-T12/)覆盖基线、裁剪、状态、真实路由、故障和回归。默认 79 项、全特性 97 项，另有隔离探针一项。历史 93 项全部保留。
- 三台独立路由实例分别确认 3、4、3 项。A 和 B 双向 Ping 及双向 TCP 内容校验通过。链路中断撤回相应路径，恢复、候选切换、配置回滚、外部替换保护、Route 与 Forwarding 重启均有实测。
- [规模与稳定性](RS-T12-stability-report.md)记录 100、1000、10000 条真实安装及内存计算。最大档安装总计 262.757 ms，撤回 217.846 ms。两轮 ARM64 混合负载均超过 300 秒，批量安装出现过 ENOBUFS，回读恢复一致。
- [物理行统计](evidence/RS-T12/inventory.log)按相对 f507798 的 Git 新增行含注释及空行，Rust 生产增加 611、删除 3，Rust 测试增加 779（含集成程序 421），验证脚本增加 238、删除 4，CI 增加 5。Network 和 Model 增加 forwarding，Cargo.lock 与第三方包集合不变。

审核条件包括共享写者下精确删除再新增的短暂换路空窗、同属性外部重建的识别边界、失同步后的全量查询成本。FIB 真实锁中毒未注入。异常残留有冲突保护，无持久化接管。长期资源增长和规模复核留至 RS-T15，正式产品编排留至 RS-T14。
