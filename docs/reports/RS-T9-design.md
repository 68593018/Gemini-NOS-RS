# RS-T9 Linux Access 设计

## 边界和公开 API

仅在 Linux 且启用 nos-platform/linux-access 时导出 [nos_platform::linux](../../crates/platform/src/linux/mod.rs)。调用者提供启用 I/O 和时间驱动的 Tokio Runtime。Product 将来负责组装，Network 负责业务决策与状态重建。当前 Router 不调用这些接口。模块无 Model、Network、Management、Product 依赖，无业务表、配置持久化、下一跳解析、路由优选或 HAL。

|入口|操作和语义|
|---|---|
|Linux::connect()|打开当前网络命名空间中的请求 socket，返回 Result<Linux>|
|links()、link(index)、link_named(name)|返回 Link 列表或单条，按内核索引或名称匹配。index 是 u32，接口重建时可复用。admin_up 来自 IFF_UP，oper_state 为可缺省的 IF_OPER 编码，6 表示 Up，0 表示 Unknown。mtu、name 和可选链路地址 mac 独立返回|
|set_up(index, bool)、set_mtu(index, u32)|只修改指定属性，等待内核 ACK|
|Prefix::new(Ipv4Addr, u8)、length()|校验 0～32，ip 保留主机位。地址使用主机 IP，路由要求网络地址|
|addresses(Option<u32>)、add_address(index, Prefix)、delete_address(index, Prefix)|Address 包含 index、prefix 和 secondary。优先 IFA_LOCAL，新增独占，删除校验精确地址与掩码。普通广播网段内存在次地址时拒绝删除主地址，避免 Linux 级联删除。点对点 peer 配置不在范围内|
|routes(Option<u32>)、add_route(&Route)、replace_route(&Route)、delete_route(&Route)|查询全部或指定表，保留 destination、gateway、output、table、protocol、scope、kind、metric、supported。数字取 Linux 原值，优先 RTA_TABLE。0.0.0.0/0 表示默认路由|
|Events::subscribe()、recv()|绑定 Link、IPv4 Ifaddr、IPv4 Route 组播组。recv 异步返回单个 Event|
|forwarding()、set_forwarding(bool)|同步读写当前线程命名空间的 /proc/sys/net/ipv4/ip_forward。初始化无写入。Linux 切换主机与路由器模式时可能重置相关默认值，本模块不写其他 sysctl|

请求方法异步借用 &mut Linux，结果统一为 Result<T>。查询采用完整 Dump 后过滤，开销随表大小增长。路由写仅支持普通单路径 unicast，要求明确表号、协议号、scope 和网关或出口。多路径、黑洞、下一跳对象、封装、未知路径属性等记录保留可识别字段并标记 supported=false，禁止写回。没有 IPv6、ECMP、VRF、策略路由、MPLS、递归、接口创建或整表清空能力。

新增使用 CREATE 与 EXCL。替换不带 CREATE，按表、目的前缀和 metric（缺省视作零）检查唯一记录及相同协议，删除另核对 scope、网关和指定出口，再带实际路径下发。调用方应分配独占的协议及路由键。内核没有跨 Dump 与修改的原子所有者检查，外部并发写同一键、接口重建和同网段地址变动仍有竞争风险。禁止用此 API 协调并发所有权。没有设置强制 onlink。

## 生命周期与失同步

[依赖评估](RS-T9-dependency-report.md)说明 MIT 库及低层收发选择。仅请求时 1 个 socket，同时订阅时 2 个，内部 Task、线程、连接池均为 0。Future 由调用者轮询，Drop 关闭 socket。请求串行使用序列号，单独的组播 socket 避免通知与应答混入。建立前必须进入目标 namespace，运行中不切换。无 Runtime 时返回 Connection，已创建的 Runtime 必须启用 I/O 和计时器。

只接受内核来源，按数据报完整读取。Dump 必须收到成功 DONE，写必须得到 ACK。序列异常、DUMP_INTR、Overrun、非零 DONE 或 10 秒超时均不交付部分结果。取消未完成请求后，下次操作返回 Connection，丢弃该句柄重新建立。超时或取消后写入结果未知，应重新查询。Error 区分 Permission、NotFound、Invalid、Exists、Kernel、Connection、Parse、Resync、Io。内核错误保留 errno，预检未找到无 errno。文件与 socket 故障保留错误文本。

先订阅，再全量查询。RTM_NEWLINK 同时表示新增、状态和属性变化，统一为 LinkUpsert。其余为 LinkDeleted、AddressAdded、AddressDeleted、RouteUpsert、RouteDeleted。按单 socket 收到的顺序提交，不去重，不保证跨 socket 顺序。Dump 与变更可能交叠，队列里可能有比快照更早的记录。上层需幂等处理并重新查询有竞争的对象。用户态最多暂存一个数据报，消费慢可导致内核队列溢出。ENOBUFS、解码或接收异常返回 Resync，丢弃旧订阅，重新订阅后全量查询。无可靠历史回放，无法识别所有丢失。无后台心跳，只有调用收发时感知异常。

## 验证环境

[scripts/linux-test.sh](../../scripts/linux-test.sh) 用 sudo 创建 UUID 命名的两个网络空间，在其中创建 Veth，ip netns exec 后才启动测试 Runtime、打开 socket。需要网络空间创建和挂载权限及 CAP_NET_ADMIN。降权用 setpriv 移除该能力并切换 UID 65534。测试程序检查网络空间标识，iproute2 只做测试注入与独立核对。超时及正常或错误退出走 EXIT 清理，无法保证主机崩溃或 SIGKILL 后的清理。
