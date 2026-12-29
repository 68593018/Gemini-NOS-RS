# 研发路线

| 里程碑 | 目标 | 阶段出口 |
|---|---|---|
| M0 | 工程及架构基线 | RS-T0 可复现验证，架构提交审核 |
| M1 | Platform Data Core | 表、访问、订阅、配置的语义与压力结果可审查 |
| M2 | Minimum NOS | 在最小产品中从管理配置到实际转发状态形成可测试闭环 |
| M3 | Reliable NOS | 在故障及升级演练中记录业务连续性与恢复边界 |
| M4 | Distributed NOS | 跨节点复制可在断链、重连和主备切换后对账 |
| M5 | Network Expansion | 按产品需求扩展协议和硬件，持续执行兼容与回归验证 |

## 第一阶段任务与验收重点

| 任务 | 范围 | 交付证据 |
|---|---|---|
| RS-T0 | 工程初始化及架构基线 | Workspace、文档、脚本、CI 配置及验收报告 |
| RS-T1 | 强类型 Table Framework | 最小键值契约与内存样例，验证类型误用、增删改查及缺失键语义 |
| RS-T2 | 数据访问及所有权管理 | 定义写者和读者能力，验证越权、冲突与释放 |
| RS-T3 | 数据订阅及变化集合 | 变化版本与快照衔接，验证重复、断档、慢读者和重同步 |
| RS-T4 | 并发及批量处理 | 明确可见性和失败边界，覆盖竞争、部分失败和批次顺序 |
| RS-T5 | 配置数据中心 | 验证三类配置、跨域事务、持久化恢复及应用结果分离 |
| RS-T6 | Platform 性能及稳定性验证 | 事前约定负载与门槛，记录两种架构的吞吐、尾延迟、内存与长稳结果 |
| RS-T7 | Platform 阶段验收及收尾 | 回归与架构复核，归档接口、测量结果、风险及 M2 准入意见 |

第一阶段以已知限制关闭，见 [RS-T7 验收](../reports/RS-T7-summary.md)。历史性能数据和限制继续有效。

## M2 · Minimum NOS

当前只执行 RS-T14。后续条目表示规划，启动需独立任务指令。M3～M5 里程碑沿用上表。

|任务|范围|状态|
|---|---|---|
|[RS-T8](../reports/RS-T8-summary.md)|工程重构及基础契约分离|提交架构审核|
|[RS-T9](../reports/RS-T9-summary.md)|Linux 系统适配|READY|
|[RS-T10](../reports/RS-T10-summary.md)|Interface 业务|CONDITIONAL READY|
|[RS-T11](../reports/RS-T11-summary.md)|Route 业务|READY|
|[RS-T12](../reports/RS-T12-summary.md)|Forwarding 业务|CONDITIONAL READY，CLOSED WITH KNOWN LIMITATIONS|
|[RS-T13](../reports/RS-T13-summary.md)|Management 与 CLI|CONDITIONAL READY|
|[RS-T14](../reports/RS-T14-summary.md)|Router 产品集成|提交架构审核|
|[RS-T15](../reports/RS-T15-summary.md)|性能及稳定性验证|已评估，V35 转入 RS-T15.1|
|[RS-T15.1](../reports/RS-T15.1-summary.md)|单线程、多线程及多核 Runtime|等待架构审核|
|RS-T16|M2 阶段验收|未启动|

### Network 业务选配

M2 暂时保留 nos-network 单 Crate，Interface、Route、Forwarding 按内部 Module 组织。后续必须按业务域拆分独立 Crate，建议 M5 启动前完成基础业务域拆分，具体时机由架构评审决定。BGP、OSPF、ISIS 等新增协议原则上各自独立。产品选择业务时同步裁剪 Management 的 CLI 命令和 Query API 依赖，未选配业务不参与产品编译，不占用运行资源。

### RS-T15 性能及稳定性跟踪

复核 [RS-T8 配对测量](../reports/RS-T8-migration-report.md) 中尚未完全解释的差异。ARM64 四读者下，10 万项写吞吐下降 13.6%，百万项下降 1.9%，百万项写入 P99.9 从 38.98 μs 增至 72.40 μs。RS-T9、RS-T10 不调整 Data Core，不重跑 RS-T6 全量矩阵。

RS-T15 同时复核 [RS-T10](../reports/RS-T10-stability-report.md) 的全量扫描成本、配置确认尾延迟和内存增长。两轮 ARM64 预热后 RSS 增加 248 / 240 KiB，P99 6.161 / 5.492 ms，最大 44.495 / 14.226 ms。RS-T11 的全量选路及跨表收敛开销也需扩大规模观察。上述采样不构成产品性能门槛。

RS-T12 的批量路由全表回读、组播溢出和控制面收敛时间留至 RS-T15 复测。跨进程持久化所有权与崩溃后接管留至 M3。

RS-T13 的大表格式化、连接并发、Startup I/O 和 RSS 长时变化也留至 RS-T15。RS-T8 至 RS-T12 的性能遗留继续保留。

### 产品形态

优先完成盒式设备 NOS，暂缓分布式 NOS。保留多板卡框式设备扩展能力，当前不建设跨节点通信和分布式数据复制。M3 及以后里程碑编号保持不变，M2 验收时统一刷新。

### RS-ADJ-10 CLI 声明式命令定义

后续以 Rust 统一声明命令语法、强类型参数和校验、帮助、补全、冲突检测、Handler 绑定及产品编译选配。RS-T14 沿用原命令实现。暂不引入跨板通信、分布式数据同步或主备框架。

RS-T14 保留 CLI 同步格式化与输出容量限制、真实内核失败至 CLI 全链路覆盖缺口和长期稳定性问题。异常退出遗留的 UDS、历史地址和路由仍需人工核实，M3 再设计接管。

### M2 验收前的 RS-ADJ-21～27 跟踪

RS-ADJ-21 要求单进程内支持多线程、多核运行。RS-T15.1 在 Product 提供单 Runtime 的部署选择，保留 CurrentThread 默认值。验收依据见[验证矩阵](../reports/RS-T15.1-verification.md)。RS-T16 须等待架构审核和显式启动。

RS-ADJ-22～27 的逐号裁决原文未随任务提供。下列方向按任务边界及 [T15 问题清单](../reports/RS-T15-bottleneck-analysis.md) 汇总，编号对应关系待架构核对。此次不实施。

|后续方向|计划与前置条件|
|---|---|
|多 Storage 扩展|保留同一表契约下选择多种存储的能力。后续规模专项比较前缀索引、有序表和现有实现的内存及更新成本。|
|Data Core 并发|保留单写多读和业务写权限。先复测争用及尾延迟，锁改动单独审核。|
|Interface|后续评估增量同步，保留真实事件丢失后的全量恢复与校验。|
|Route|规模扩展前验证下一跳查找、依赖更新及版本一致性。|
|Forwarding|评估增量下发与定点回读，保留所有权、确认、失败可见性和周期核对。|
|Management|后续评估大表分页与同步工作预算，保留 RS-ADJ-10 声明式 CLI 和按产品编译裁剪。|

仍以盒式设备优先，保留多板卡框式设备扩展要求。Network 按业务域拆分独立 Crate 的计划继续有效，建议在 M5 前完成基础拆分。M3 另行处理异常接管，跨板通信、分布式复制和 HA 不在本阶段实施。
