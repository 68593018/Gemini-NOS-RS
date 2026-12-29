# RS-T11 IPv4 Route 设计

## 配置事务和依赖注入

[集成程序](../../tools/route-check.rs)中的测试类型 Product 包含 Interfaces 和 Routes，实现 serde 序列化和 Contract::Validate，依次校验两个域。唯一的 Config<Product> 持有 Running。begin 得到一个 Candidate，Drop 取消，任一域不合法时 commit 不更换快照。rollback 产生新版本，save/load 处理同一份完整 Startup。没有新增 Platform 接口、独立域提交或中转 Task。正式产品组装留到 RS-T14。

两份 Config::subscribe() 都指向同一 Running，两方拿到 Arc<Snapshot<C>> 后通过调用方提供的函数投影，读取同一产品版本号和各自的配置域。Interface 的 Manager::projected 与 Route 的 Manager::new 只依赖泛型 C 和只读函数。若本域值相等，仅推进所见配置版本。静态配置 Vec 重排属于值变化，会重新计算，但结果相同不会写 RIB。独立 Interface 仍可调用 Manager::new(Config<Interfaces> 的订阅等参数)，沿用 RS-T10 重复提交触发重试的行为。统一事务中恢复外部漂移需要真正的接口域变化或重启。

提交原子性覆盖配置。两个业务异步运行，均可跨过中间版本。新静态配置可能先对旧实际接口求值，接口变化后重新求值。应用结果和 RIB 不随配置一起原子更新。

## 公共模型

[nos_model::route](../../crates/model/src/route.rs) 仅依赖 Contract、serde 和标准库。

|类型|语义|
|---|---|
|Prefix|Ipv4Addr 与长度 0～32，私有字段。new、反序列化均按掩码清主机位。network、length、contains、broadcast 提供只读操作。/0 规范化为 0.0.0.0/0，/32 保留原地址，/31、/32 无定向广播|
|StaticRoute、Routes|目的前缀和 IPv4 网关，允许同一目的多个不同网关。Validate 拒绝规范化后的重复对、网关首字节为 0、127 或 224～255 的地址。目的键按 IPv4 CIDR 表示，不对目的地址段施加策略过滤。校验不读取运行状态|
|Source、NextHop、Entry|来源 Connected 或 Static，下一跳包含可选网关、出口名和实际索引，Entry 另带规范目的前缀|
|RibTable|TableSpec 的 Key 为 Prefix，Entry 为已优选 Entry，一个前缀一项。没有独立 Local、Broadcast 或 FIB 表|

## 选路

1. 收集所有实际本机地址，包括 Down 接口，避免将本机地址当作网关。只有 Admin::Up 且 Oper::Up 或 Unknown 的接口参与直连计算。Unknown 允许 Loopback 和虚拟接口，其他状态含未知新编码 Other 保守排除。
2. 每个实际地址按长度归入规范前缀。相同出口重复的网络只算一次。同前缀多个直连候选按接口名、索引升序选定一个。名称更改及索引复用均从当前快照重算。
3. 每个静态网关仅在全部可用直连前缀中匹配最长前缀。无匹配为 Unreachable，本机为 Local，匹配网络的网络地址为 Network、广播为 Broadcast，/31 两端均可用。同一最长匹配有多个不同出口为 Ambiguous。即使对应直连 RIB 已选定一个出口，也不替歧义网关猜测出口。无递归、ARP 探测或端到端存活检测。
4. 先放入直连优选项，再按目的及网关数值升序遍历静态候选。每个目的的首个可解析候选填补空位。无效候选不占位，直连优先，网关更小的可用 Static 优先。最优项失效后其他有效项可接替。只发布差异。

## 运行、有效性及恢复

[Route Manager](../../crates/network/src/route/mod.rs) 持有一个 RIB WriteHandle。集成时调用者为 Interface、Route 各启动一个 Tokio Task。Route 不创建 Runtime、线程或 socket。Interface 复用原有两个 Netlink socket。接口查询新增 Query::subscribe()，只读克隆已有 watch 接收端。Report、Application、SyncState 移入 interface_status 并由 interface 重导出，Route 可独立使用这些类型。

Route 输入包含配置订阅、配置投影、watch::Receiver<Input>、非零接口订阅容量、同一 RIB 的写读句柄。Input 将 InterfaceTable ReadHandle 与对应 Interface Report 接收端配对。接口实例重启时调用者一次替换 Input，旧订阅释放，先撤回旧实例结果，再订阅新表。Route 重启创建新表和 Query，最新配置与有效接口全量构建。旧 Query 为 Stopped。

- Starting 后若 Interface 为 Starting、Lost、Stopped 或发送端关闭，Route 进入 Waiting，撤回 RIB，静态项保留 Configured。空表也依赖 watch 唤醒。无需轮询 Query。
- Interface Ready 时标记 Computing，用现有订阅的 resync 在一次同步读锁下复制全表及版本，释放锁后计算。收到 Changes 或 ResyncRequired 同样全读，后者计入 resyncs。检查结果前后同步状态与 recoveries 代数，遇失效或输入更换丢弃计算。Lost 和 Ready 被 watch 合并时，恢复计数变化仍触发撤回和重建。
- 通过 apply_batch 提交差异的 Upsert 和 Remove，最后发布 Ready。独立 RIB 读者按 Change Set 重读，慢读者溢出后 resync。配置源关闭或表中毒返回错误。停止信号或其发送端关闭可结束 run，Drop 标记 Stopped、清空诊断和撤回路由，释放订阅与写句柄。同步计算期间停止需等该次计算让出执行权。

跨 watch、InterfaceTable、RIB、Query 无事务锁。通知可能合并，旧结果在消费者被调度前短暂可见，不能保证瞬时同步。使用者应只在 Ready 时消费，组合查询前后检查同步状态和版本，变化时重读。稳定输入下依靠最新快照收敛。表关闭、重绑和失效通过全量替换处理，未提供跨进程连续性。

## 查询和版本

Query::all 按前缀排序，get 按精确 Prefix 查询。statics 返回不可变 Arc 映射。Configured 为等待有效输入，Unresolved 携原因，NotSelected 携已解析但落选的下一跳，Selected 表示进入 NOS RIB。report 返回 Sync、config_version、interface_version、rib_version、calculations、changes、resyncs。配置版本表示已消费的产品修订，接口版本为本次计算读取的表版本，RIB 版本随实际行修改推进。三者不能互换。Query 不提供写句柄或 CLI 输出，Selected 不表示已安装到 Linux。

## 复杂度和裁剪

设接口数 I，地址数 A，不同直连网络数 D，静态候选数 S，优选项数 R。使用有序集合和映射，全量扫描直连前缀解析各静态网关，时间约 O(I + A log(A+1) + S log(S+1) + S×D + R log(R+1))，临时空间 O(I+A+S+R)。差异写仅提交变动行。全量重算在大 D、大 S 和频繁事件下有成本，未设容量上限，没有引入 Trie 或增量索引。

Linux 的 nos-network/route 只需 Model 的公共类型、Platform Config/Data 及 Tokio，单独构建不启用 linux-access。Interface 选择 linux-access。Cargo.lock 仅为 Network 增加已有 serde 的测试引用，未引入第三方新包。RS-T12、动态协议、Management 和正式产品组装均未实施。
