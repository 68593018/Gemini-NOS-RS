# 研发路线

| 里程碑 | 目标 | 阶段出口 |
|---|---|---|
| M0 | 工程及架构基线 | RS-T0 可复现验证，架构提交审核 |
| M1 | Platform Data Core | 表、访问、订阅、配置的语义与压力结果可审查 |
| M2 | Minimum NOS | 在最小产品中从管理配置到实际转发状态形成可测试闭环 |
| M3 | Scalable NOS | 按业务域独立编译、裁剪与装配，逐项验证可扩展性 |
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

RS-T16 已完成阶段验收。M3～M5 沿用既有编号，规划顺序与启动授权分开管理。

|任务|范围|状态|
|---|---|---|
|[RS-T8](../reports/RS-T8-summary.md)|工程重构及基础契约分离|提交架构审核|
|[RS-T9](../reports/RS-T9-summary.md)|Linux 系统适配|READY|
|[RS-T10](../reports/RS-T10-summary.md)|Interface 业务|CONDITIONAL READY|
|[RS-T11](../reports/RS-T11-summary.md)|Route 业务|READY|
|[RS-T12](../reports/RS-T12-summary.md)|Forwarding 业务|CONDITIONAL READY，CLOSED WITH KNOWN LIMITATIONS|
|[RS-T13](../reports/RS-T13-summary.md)|Management 与 CLI|CONDITIONAL READY|
|[RS-T14](../reports/RS-T14-summary.md)|Router 产品集成|提交架构审核|
|[RS-T15](../reports/RS-T15-summary.md)|性能及稳定性验证|V35 经 RS-T15.1 处理，V44 保留|
|[RS-T15.1](../reports/RS-T15.1-summary.md)|单线程、多线程及多核 Runtime|CONDITIONAL READY，CLOSED WITH KNOWN LIMITATIONS|
|[RS-T16](../reports/RS-T16-summary.md)|M2 阶段验收|CONDITIONAL READY，待最终架构审核|

### Network 业务选配

M2 暂时保留 nos-network 单 Crate，Interface、Route、Forwarding 按内部 Module 组织。后续必须按业务域拆分独立 Crate，建议 M5 启动前完成基础业务域拆分，具体时机由架构评审决定。BGP、OSPF、ISIS 等新增协议原则上各自独立。产品选择业务时同步裁剪 Management 的 CLI 命令和 Query API 依赖，未选配业务不参与产品编译，不占用运行资源。

### M2 结转与正式裁决

详见 [RS-T16 架构裁决](../reports/RS-T16-architecture-decisions.md)、[性能基线](../reports/RS-T16-performance-baseline.md)与[限制清单](../reports/RS-T16-known-limitations.md)。本次确认下列方向，实施细节按专项评审。

|编号|方向|衔接点|
|---|---|---|
|RS-ADJ-21|正式支持多线程、多核，默认 CurrentThread|已交付，持续按设备验证线程与资源预算|
|RS-ADJ-22|下一跳解析复用通用 Patricia Trie 的最长前缀查询|与 ADJ-24 联合评审，避免重复建设 LPM 索引|
|RS-ADJ-23|增量下发，RIB/FIB 均管理本地、直连路由。Interface 配地址，Linux 优先自动生成|正常流程避免全量 Dump，不建全量 Kernel Route Cache，保留异常恢复。确认与安全 Replace 待审|
|RS-ADJ-24|Platform 通用多 Storage，分离基础存储与扩展查询|HashMap、BTreeMap、Patricia Trie、HashMap＋有序索引。接口和优先级待审|
|RS-ADJ-25|Interface 增量状态同步|保留初始化和异常时的全量恢复|
|RS-ADJ-26|保留 Data Core 并发控制|针对读写争用及尾延迟按实测决定是否优化|
|RS-ADJ-27|区分下发成功、失败、结果未知|真实内核删除失败仍待验证，保留所有权前提|

## M3 · Scalable NOS

当前以 [RS-T36 送审基线](../reports/RS-T36-summary.md)、[任务追溯](../reports/RS-T36-task-traceability.md)与[裁决核查](../reports/RS-T36-architecture-audit.md)为准。T35 已带限制关闭。M3 等待正式审核，M4 仅做差距分析。下表保留 T20 时点记录。

|任务|范围|实际状态|
|---|---|---|
|RS-T17|架构原型验证|已关闭，[独立原型](../../prototypes/rs-t17/README.md)|
|RS-T18|Crate、Model 拆分及工程结构调整|已审核并快进合入 main，见[验收矩阵](../reports/RS-T18-verification.md)|
|RS-T19|Data Core 多 Storage 接口及公共表访问机制|已通过有条件审核并快进合入 main，见[验收矩阵](../reports/RS-T19-verification.md)|
|RS-T20|BTreeMap Storage 正式实现与验证|已实施，待架构审核，见[验收矩阵](../reports/RS-T20-verification.md)|

本次仅执行 RS-T20，保留后续专项范围。

### RS-T16 时的历史里程碑建议

优先完成盒式设备 NOS。暂缓分布式 NOS，保留多板卡框式设备的扩展能力。下列任务包均为建议，未分配正式任务编号，也未启动新阶段。

|沿用里程碑|建议拆分与先后关系|建议出口|
|---|---|---|
|M3 Reliable NOS|先定义单节点资源身份与接管边界，再验证异常退出、任务故障、配置损坏与恢复，最后演练故障恢复及升级|进程重启后能解释存量 UDS、地址和路由归属，恢复 Running 与实际转发状态，记录中断和回退|
|M4 Distributed NOS|保留编号，暂缓实施。先记录多板卡产品的资源作用域、权威写者和故障域要求|开展跨板通信、复制、HA 前另行审核需求及启动条件|
|M5 Network Expansion|建议在扩展前完成基础业务域拆分。评估完整接口类型、IPv6、动态路由，按协议分项审核|独立选配业务和命令，可验证各产品的依赖、资源及互通性|

跨阶段建议先评审通用 Storage 与查询能力，再按规模组织 Route 增量计算、Forwarding 增量确认及 Interface 增量同步。每项都应对照 M2 的正确性和资源基线，保留异常重建测试。优先次序由架构确认。

RS-ADJ-10 声明式 CLI 继续纳入计划，统一命令语法、强类型参数、帮助、补全、冲突检查和 Handler 绑定。与 Network 分域及产品编译选配共同验证 Management 命令和 Query API 裁剪。分页、容量与同步格式化成本另行评审。
