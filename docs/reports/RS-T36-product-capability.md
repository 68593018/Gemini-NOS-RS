# RS-T36 M3 产品能力与容量

|分级|对象|已核边界和证据|
|---|---|---|
|已实现且验证|盒式 Linux|每实例一个 nos-router 进程，外部本地 nos-cli。三路由器、两主机同宿主 netns，两向 Ping/TCP/UDP，见[回归](RS-T36-regression-report.md)|
|已实现且验证|CPU、Runtime|ARM64 与 x86_64 原生 Verify，默认 CurrentThread，多线程 1/2/4 和 Auto。T15.1 两核并行，T35 本机 Auto=2|
|已实现且验证|Interface|名称、Admin、MTU、IPv4 地址、事件和恢复。validate_capacity 限 1024 名，[T31 Linux 实测至 1000](RS-T31-performance-report.md)，不保证所有地址替换安全|
|已实现且验证|静态 IPv4|配置键上限 16,384，[T35 达上限](RS-T35-resource-report.md)。不同网关分别占键。直连优先，每目的一个最优，内核转发，静态按 ACK 确认，独占前提见[设计](../architecture/core-network.md)|
|已实现且验证|CLI|本地 UDS 最多 16 会话，满载不保留写席。RIB/FIB 全表每页 256，业务 1–1024，实时弱一致。其他单帧边界见[T33](RS-T33-cli-streaming-design.md)|
|已实现且验证|配置|会话 Candidate、统一 Running、校验与冲突、Commit、有界回滚、Save、Startup 恢复及离线转换。默认 128 记录和 10000 键次，容量上限不等于可回滚规模|
|已实现且验证|选配|16 种构建验证、8 种管理域组合。Router 固定三业务和管理，不提供多 SKU|
|已实现且验证|有限耐久性|[T35](RS-T35-stability-report.md) 两个小表拓扑并行，current 1800.058 s、双 Worker 1800.394 s，各 50 次重启，增删改、Admin、保存和四读，最终 FD 14，残留 Task 0|
|已实现但验证不足|异常和规模|真实内核拒删、长时过载、断电、1024 口与满路由叠加未充分验证。x86_64 无实机性能，四核扩展未知。百万 Trie/Route 仅内存试验|
|未实现|网络扩展|独立 Local 路由源、动态协议、递归、ECMP、IPv6、VRF、自主管理逻辑接口、硬件转发、无损升级均不计入交付|
|明确暂缓|分布式|不含跨节点复制及控制面主备|

[测量口径](RS-T36-performance-baseline.md)和[历史缺陷](RS-T36-known-limitations.md)共同约束以上结论。
