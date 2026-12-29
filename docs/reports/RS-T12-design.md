# RS-T12 IPv4 转发设计

## 运行边界

五个 Namespace 中的 R1、R2、R3 各运行一个测试进程。进程进入独立 netns，显式打开 ip_forward，创建一个 current_thread Tokio Runtime、一个 Config Center 和三张独立表，启动三个业务 Task。Host A 与 Host B 通过两侧 LAN 访问，两个 /30 网络连接路由器。主机默认网关由脚本设置，路由器端口地址经 Interface 配置。正式产品编排留在 RS-T14。

```text
Running Config ─┬─ Interface → Linux Access → 接口实际状态 → InterfaceTable ─┐
                └─ Route ←───────────────────────────────────────────────┘
                    ↓ RibTable + Route Status
                Forwarding ↔ Linux Access ↔ Linux main
                    ↓ 实际确认
                FibTable + 应用结果 → Query
```

[Manager](../../crates/network/src/forwarding/mod.rs) 持有一个独占写句柄、输入 watch、Linux 连接工厂、状态发送端和进程内路径记录。调用方注入同一张 FIB 的读写句柄，运行 run 并通过 oneshot 停止。没有单路由 Task。配置投影、可达性和优选仍归 Route。Forwarding 只消费选定路径。Platform 只处理通用 Linux 类型。默认编译图不变，forwarding 启用 route、nos-model/forwarding 及 linux-access，组合测试另开 interface。单独 route 仍可脱离 Netlink 编译。六成员 Workspace、Cargo.lock、Data Core、Management 和 Router 保持不变。

## 有效性与协调

[Route Query](../../crates/network/src/route/mod.rs) 的 subscribe 返回只读 Status，复用现有 View watch。current 读取最新报告，snapshot 同时确认已见，changed 等待变化，closed 识别发送端退出。调用方持有外层 watch 发送端，重启 Route 时一次替换 Input 内的表和 Status。不同实例的相同表版本没有可比性。

|输入|动作|
|---|---|
|Starting、Computing|暂停写入，保留仍能由实际查询验证的路径|
|Ready|用 Change Set 订阅的 resync 复制表并取得同一读锁下的版本，匹配 report.rib_version 后协调|
|Waiting、Stopped 或源关闭|撤回已知受管静态路由，撤销 FIB 确认，保留内核直连|
|状态或表先到、订阅溢出、实例替换|检查最新状态并重新读取全量表。存在版本差时等待，不按旧行写入|

空表也受 watch 驱动。合并通知采用最终有效状态，已合并的中间 Waiting 无需重放。协调在异步查询后、每次写之前和发布之前检查绑定、状态及 Ready 版本。表锁只覆盖数据复制或同步提交。已发出的 Netlink 消息可能在新版本出现后完成，成功写入仍登记归属，由下一轮收敛。表、报告、链路、路由 dump 和事件之间没有跨对象事务。读者按同步状态和 RIB 版本判断，跨多次调用需要重读。外部变化可能短暂落后一个协调周期。

先订阅再查询，事件触发回读，3 ms 内合并突发事件，空闲 2 秒复核。查询或组播失同步时撤销 FIB，记录 Lost 和 last_loss，重新建立两个 socket，从 100 ms 到 2 s 退避，成功协调后重置。完整快照复核内存中的所有权。单条拒绝保留内核错误，继续无关路径，后续输入变化或定时复核再处理。冲突本身不触发写入。持续高频外部输入仍会增加扫描和失败重试成本。

## 内核范围与所有权

- [公共模型](../../crates/model/src/forwarding.rs) 的 FibTable 以 Prefix 为键，Confirmed.path 直接复用 route::Entry 及 Source、NextHop、接口名和索引，另存实际表号、协议、优先级。只发布当前业务范围内已确认的 IPv4 单路径。缺少确认时不发布。RIB 保留优选结果。
- [路径检查](../../crates/network/src/forwarding/kernel.rs) 限 main 254，实际接口名和 ifindex 必须一致，admin up 且 oper up 或 unknown。Connected 仅确认唯一、受支持的 unicast、kernel 2、link scope 253、无网关且出接口一致的行。多候选保守报告 Conflict，不推测 Linux 选择。local 255 的 loopback、主机本地地址和广播记录均不镜像。缺少 main 行报告 Failed。直连永不写删。
- Static 使用 main、unicast、scope 0、显式网关和 OIF、metric 4242、protocol 242。[本机头文件和 iproute2](evidence/RS-T12/preflight.log) 未分配 242，项目早期测试使用 77 和 99。242 仅为项目约定，部署需核查本地协议注册。每次成功新增保存完整路径及接口名，ACK 只作为写入依据，回读成功后才发布。无进程内记录的同协议行也视作外部。多候选、未知属性或属性不匹配拒绝接管，原路径消失则丢弃记录。外部删除后仍有有效需求时重建。
- RS-T9 提供 routes、add_route、replace_route、delete_route、Events 和系统转发开关。共享写入条件下 NLM_F_REPLACE 无法比较旧所有者，检查与替换之间可能覆盖外部写入。因此选择精确删除后独占创建，接受换路瞬断。外部同前缀存在时不新增。删除先核对 dump 中的完整记录，使用 [delete_gateway_path](../../crates/platform/src/linux/route.rs) 将协议、非零 metric、路径等传给内核，避免逐条重复全表查询。Linkdown 作为动态链路标记处理，业务另外核实链路。带首选源的网关路径不作为可写简单路径。
- 不能识别外部逐属性完全相同的重建，尤其在事件丢失或同名同索引复用后。并发写者没有内核级租约。不同 metric 的外部行在查询后并发加入可能短暂共存，复核时仅撤回己方行。需要避免外部工具复用本项目完整属性。M3 再处理持久化归属和崩溃接管。

## 查询及退出

Query::all、get 返回已确认 FIB，application 返回 Pending、Installed、Failed 或 Conflict，differences 返回尚未安装的期望项。report 包含状态、Route 状态、版本、逐前缀应用和撤回错误、剩余记录、最近失同步原因以及写入、拒绝、dump、事件、溢出和协调统计。Ready 表示完成一次观察，业务成功还要核对 applications 与 withdrawals。

停止在请求之间生效，等待在途请求，撤销公开确认，重新查询、删除可核实的己方行并复查。必须等待 Task 返回。清理失败保留 Lost、remaining 或 withdrawals。Drop 只尝试同步失效并标记异常，无法完成异步清理。表锁中毒会返回 Table，此时读者也可能读失败。崩溃、超时丢 ACK 或清理异常可能留下无法安全接管的静态路由，后续实例报告冲突。此阶段不提供 HA。
