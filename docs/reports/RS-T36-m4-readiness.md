# RS-T36 M4 接入条件评估

具备有条件开展单节点基础业务设计的能力。现有强类型模型、表、订阅、配置、任务、查询和选配能承载第一批工作，暂无普遍扩建 Platform 的实测前提。涉及新对象身份、跨表语义和写权的变更需先审。下表是建议依赖顺序，不是排期或授权。

对照本地 Gemini-NOS-Repo-All/gemini-nos-components，版本 b4e444e9dbcd442a85914244b2540bd41b3a852d。以下命名相对 components，各目录下文件位于 src。只取设计经验，未运行旧系统。I、R、F 各含对应 Model 与业务，L 指 nos-platform linux，所有配置变更同时评估 Management、CLI 和 Startup 兼容。

|建议顺序|当前差距|涉及 Crate 与可能的公共契约|旧实现参照与待裁决问题|
|---|---|---|---|
|1 Loopback|只协调已有 Linux 口，缺逻辑创建销毁|I、L，Settings/State 类型和身份|network/IfMgr ifmgr_state.c 区分 Loopback 与普通链路。审定所有权、Oper 和 Local 来源|
|2 子接口|无父口和子口生命周期|I、L，父引用、绑定和状态传播|同文件 SUBIF 分支。审定父删除、重建及名称复用|
|3 VLAN|无 VLAN 对象和二三层边界|I、L，VID、成员关系和配置约束|IfMgr VLANIF 与 switch/L2SwitchMgr 分工。明确打标子口、桥域和三层口范围|
|4 VRF 范围评审|当前只用单命名空间 main|I/R/F、L，实例键、表号和作用域|network/VrfMgr vrfmgr_store.c 与 router/RibMgr ribmgr_vrf.c 的存量扫描和上下文创建。先审隔离、销毁和路由位置独占范围，实施可分期|
|5 IPv6|Prefix、网关和 Linux 路径限 IPv4|I/R/F、L，地址族、前缀规范、链路本地作用域|router/FibMgr fibmgr_krt_real.c 的 AFI 分支。审定双栈表、邻居及本地地址确认，不将 IPv4 metric 规则直接外推|
|6 多协议候选|直连和静态，单选优|R 与协议 Crate，来源身份、代次、撤销和优先级|RibMgr ribmgr_submit.c 的积压和重试，ribmgr_route_store.c 的路径存放。需裁决重启清退与选优责任|
|7 递归|resolve 仅直连扫描|R，解析结果、依赖失效和失败原因|ribmgr_resolve.c 的 seen 与深度保护。先审 ADJ-22、循环检测、最大深度和扇出预算，勿直接移植常量|
|8 ECMP|单 Entry 单下一跳，单路径 ACK|R/F、L，路径集合、顺序和确认粒度|ribmgr_route_store.c 限制路径数。需审等价判据、部分失败、整组替换及恢复|
|9 动态协议|无邻接、报文、策略或撤路输入|未来独立协议及 Model、R、Management、Product，接口 Reader、配置及查询|router/Ospf ospf_neighbor.c 的邻接与数据库交换，BgpRouteIPv4 bgp_route_ipv4_path.c 的属性去重。先审协议 I/O、状态机、重同步与退出撤路|

需求若只涉及 IPv4 单实例，可先验证接口生命周期，再评审最小协议接入范围，不把全表能力当作首个业务的硬前置。准入回归覆盖 V32 实际流量与内核、同位置竞争、索引重用、共享下一跳风暴、慢订阅和失步、断开及强杀、混合读写尾延迟。协议规模必须重新定预算。未设计公共多协议入口，未启动后续任务。
