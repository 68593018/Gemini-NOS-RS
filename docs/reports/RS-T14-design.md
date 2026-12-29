# RS-T14 产品设计

## 产品边界和依赖

[main.rs](../../products/router/src/main.rs) 解析 [args.rs](../../products/router/src/args.rs) 的启动参数，创建一个 Tokio current_thread Runtime。[product.rs](../../products/router/src/product.rs) 在目标 Linux 网络命名空间完成组装。实例独立持有配置、三张表、Linux 连接、会话与信号接收器。多实例依赖部署时隔离 Namespace、UDS、Startup。没有跨进程配置锁，部署方必须保证每个文件只有一个保存中心。

[Cargo.toml](../../products/router/Cargo.toml) 为 Model 选择 running-interface、running-route 和 forwarding，为 Network、Management 选择 interface、route、forwarding，为 Platform 选择 linux-access。这样整个 Workspace 默认构建会包含 Netlink。单独构建默认 Platform 或排除产品时仍无 Netlink。独立 client 构建的 nos-cli 只承担交互和 UDS 请求。未变更 Data Core、Network、Contract、Model 或业务选配规则。

## 启动和数据流

1. 安装 SIGINT 与 SIGTERM 监听，检查两个路径的私有目录、所有者和规范化后的路径。仅缺少文件时允许空 Running。拒绝目录、符号链接和其他特殊 Startup 文件。
2. [Config Center](../../crates/platform/src/config/persistence.rs) 校验封装长度、CRC32 与格式版本，解码 JSON 并验证完整模型，保留原版本。新增 LoadTimes 与 load_timed 分段计时，原 load 复用同一路径并丢弃计时。产品外层计时只能得到总时间，二次读取会引入不同快照和重复开销。没有变更持久化格式或事务。启动错误退出，原文件保留。
3. 一个 Arc&lt;Config&lt;Running&gt;&gt; 分别向 Interface 和 Route 投影 interfaces 和 routes，Management 共享同一中心。share_table 为 InterfaceTable、RibTable、FibTable 各分配一个写者，依次移交对应 Manager。Route 的输入为接口读句柄及状态 watch，Forwarding 的输入为 RIB 读句柄及状态 watch，各使用容量 256 的表订阅。Interface、Forwarding 使用各自的 Linux 查询和事件连接。实际转发由 Linux 负责。
4. Management 持有三个 Query、Startup 路径和产品身份。新增 [Management::with_identity](../../crates/management/src/server.rs) 避免 Management 写死产品名或误用库版本。旧构造入口保留原默认值。绑定 UDS 保留端点后检查有效 CAP_NET_ADMIN 和 IPv4 转发开关。仅显式授权时设置开关，停止时不重置。已有端点由原保护逻辑处理。端点已绑定与 CLI 已响应分别记录。
5. 启动 Interface、Route、Forwarding 和 Management 主任务。每个连接使用一个会话任务，最多 16 个，磁盘操作沿用 Tokio 阻塞池。独立 nos-cli 通过 UDS 访问，服务端调用现有事务和业务 Query。Commit、Save 和实际应用分开。即使事务已提交，接口仍可失败、候选可未解析、路由可冲突。CLI 跨对象查询最终一致。

## 可观察性和退出

启动日志基于 main 入口单调时钟。记录进程、Running、绑定并派发任务、初始版本 Interface Ready、匹配接口及表版本的 RIB Ready、对应 RIB 的 Forwarding Ready。FIB 观察还检查当前应用均 Installed、无撤回错误和各表行数。仅覆盖当时已选 RIB，可能为空，不能用来推断所有配置候选可达。首次确认、版本改变或 30 秒后结束启动观察。超时后仍可通过 CLI 核实。跨对象读取期间可能有变化，实测另比对每条路径与数据面。启动观察不阻塞管理接入。

组装失败时释放本地对象及自有端点。运行期监测四个 JoinHandle，任一异常结束或收到信号，依次通知并等待 Management、Forwarding、Route、Interface。单个失败不跳过其余清理。Management 结束会话、释放 Candidate 和 UDS，Forwarding 核实归属后撤回本实例静态路由。记录剩余任务，释放连接和 Runtime。清理错误返回非零。未设置强制杀死超时，慢 I/O 可能拖延退出。

正常退出保留内核接口设置，重启可观察已有地址，但新进程不能随意删除历史地址。SIGKILL 不运行异步清理。残留 Socket 阻止启动。历史静态即使 protocol 242、metric 4242 也无本实例所有权记录，按冲突处理。见 [真实验证](RS-T14-verification.md)。M3 再设计历史接管，不提供 HA 或无损重启。

## 复现

[实验环境](../../scripts/nos_env.py) 建立 A—R1—R2—R3—B，Host 分别为 192.168.1.10/24 和 192.168.3.10/24，默认网关为各 LAN 的 .1。R1 至 R2 使用 10.0.12.1/30 和 .2，R2 至 R3 使用 10.0.23.1/30 和 .2。[实验控制](../../scripts/nos_lab.py) 通过 PID、启动时间、命名空间和可执行文件核验进程，用 pidfd 发送信号。[验收程序](../../scripts/verify_router.py) 仅用正式 nos-cli 写业务配置。R1、R3 分别指向 R2，R2 分别指向两侧下一跳。重启期间保留命名空间，直接读取文件。参见[操作指南](../user-guide/router.md)。
