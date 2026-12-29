# RS-T9 Netlink 依赖审核

按 crates.io 索引排除预发布和撤回版本。下列稳定版本与 [Cargo.lock](../../Cargo.lock) 一致。[cargo info](evidence/RS-T9/libraries.log) 中 latest 指向的 1.0 RC 未选。依赖数量按 Linux 下普通和构建边、包名与版本去重，间接列不重复计直接依赖。

|库|稳定版本|许可证|声明 Rust|直接|仅间接|用途|
|---|---|---|---|---:|---:|---|
|[rtnetlink](https://docs.rs/rtnetlink/0.24.0/rtnetlink/)|0.24.0|MIT|1.85|9|20|支持接口、地址和路由查询修改，含 Tokio 和组播连接|
|[netlink-packet-route](https://docs.rs/netlink-packet-route/0.34.0/netlink_packet_route/)|0.34.0|MIT|1.77|5|5|路由族报文及属性编解码，无独立连接|
|[netlink-proto](https://docs.rs/netlink-proto/0.14.1/netlink_proto/)|0.14.1|MIT|1.85|6|14|异步请求复用与通知转发，需要驱动 Connection，无业务语义|

Platform 新增 1 个直接可选依赖 rtnetlink，复用其 LinkUnspec、AddressMessageBuilder、RouteMessageBuilder、MulticastGroup 和重导出的 packet、sys 模块。默认 tokio_socket 兼容已有 Tokio 1.55.1。高层 [Connection](https://docs.rs/netlink-proto/0.14.1/src/netlink_proto/connection.rs.html) 内部无界转发，并可隐藏 DONE 等控制信息。为限制事件缓存、保留完整 ACK/DONE 与接收错误，直接驱动重导出的 netlink-sys 0.9.0 TokioSocket。使用现成序列化与解析，仅跟踪请求序列、帧边界和终止条件。没有自行实现协议栈。

Rust 1.101.0，Linux ARM64 原生、x86_64 [交叉检查](evidence/RS-T9/x86-check.log) 与双原生 runner 分开记录。未实测最低 Rust 版本。按 cargo tree 的 normal,build 图，Platform 默认外部包 8，开启 linux-access 或全部特性 36，增量 28（1 直接、27 间接）。锁文件全目标含开发依赖 13 → 41，原有所有版本保留，包括 serde 1.0.230、serde_json 1.0.157、tokio 1.55.1。两种口径增量相同，包集合不同。默认图无 Netlink，Model 和 Contract 无新增依赖。

[审核原始记录](evidence/RS-T9/audit.log)包含许可证、MSRV、完整版本和 RustSec 命中条目。使用 [RustSec 快照](https://github.com/RustSec/advisory-db/tree/488409539a41dad06af92ce9b896740d80d25e19) 运行 `python3 scripts/audit-linux.py /path/to/advisory-db`。对每个锁定版本逐一核对公告中无上界的修复区间，未发现适用的已知重大问题。仅覆盖该快照的公开 Rust 公告，不能排除未披露缺陷。第三方库如 netlink-sys 在系统调用与文件描述符处理上含 unsafe，工作区继续 forbid unsafe_code。
