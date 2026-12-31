# RS-T34 现状审计

审计基准为 [e97b8b8 的 Product](https://github.com/68593018/Gemini-NOS-RS/tree/e97b8b8/products/router)。[完整前后源码](RS-T34-assembly-design.md) 与原始包 audit 可对照。核对了单一二进制、三项业务、Management 和 Platform 配置实现。

## 现有调用链

1. main 记录起点，Args 解析产品版本、路径、转发开关及 worker。Tokio Builder 按原参数创建 CurrentThread 或 MultiThread，enable_all 后 block_on。
2. product::run 监听 SIGINT/TERM，检查私有目录、文件类型、路径冲突。load 解析历史记录数和键预算，调用 Configuration::product → bind → ConfigTables，按 feature 调用 Interface 和 Route 的 register_config，startup 校验、恢复并绑定同一 ConfigCenter 的两个 ConfigTable。读取初始版本。
3. Product 用 share_table 新建 InterfaceTable，订阅接口配置，向 Manager::new 传写者、同表 reader 和 Linux socket 工厂。复制 Query 的状态通知和 reader 组成 route::Input。
4. Product 调 create_rib，订阅静态路由配置，向 Route 传配置、watch receiver、容量和读写对。Route Query 的 Status 与 RIB reader 再构成 forwarding::Input。Product 调 create_fib，传容量、读写对和 socket 工厂。三处 Manager 已自建业务状态，持续订阅、计算和内核操作在各自 run 中。
5. Product 记录身份，把三个 Query 交给 Management::new。后者构建声明式命令表。Server::bind 预占 UDS，随后检查 CAP_NET_ADMIN 和转发开关。四个 oneshot 对应四个任务，按 Interface、Route、Forwarding、Server 顺序 spawn。调度次序不保证就绪次序。
6. 观察初始配置版本、表版本、确认行数，遇配置版本变化或超过 30 秒停止观察。收到信号或发现任务退出，依次停止 Management、Forwarding、Route、Interface，等待全部 join。main 最多 5 秒检查存活任务，drop Runtime，返回退出码。spawn 前失败沿 Result 返回，局部对象析构。

## 依赖和所有权清单

|对象|基线创建与选型|写入、读取及传递|T34 变化|
|---|---|---|---|
|InterfaceTable|Product 用默认 HashMap|iw → Interface Manager，it → Manager、Query、Route 和 Product 观察|Interface 建表，Query 借出 reader|
|RibTable|Product 调 Route 工厂，Route 选 Patricia|rw → Route Manager，rt → Manager、Query、Forwarding、Product|工厂由 Route 调用|
|FibTable|Product 调 Forwarding 工厂，Forwarding 选 Patricia|fw → Forwarding Manager，ft → Manager、Query、Product|工厂由 Forwarding 调用，Product 无需 ft|
|InterfaceConfigTable|Interface 注册 BTreeMap 与校验|ConfigCenter 事务写，Management 绑定，Interface 订阅|订阅移入 Interface|
|StaticRouteConfigTable|Route 注册 BTreeMap 与校验|同一中心写，Management 绑定，Route 订阅|订阅移入 Route|
|Management、Forwarding 配置|无额外业务配置表|Management 负责会话、统一提交及持久化入口|不变|

写句柄在基线也只短暂经过 Product，从未有第二写者。问题是调用方可错配同类型读写对，重复决定 256 容量，并遍历 Forwarding 的应用状态。已有工厂、状态通知、显式 watch 连接、业务 CLI、配置恢复和失败清理均可沿用。无需变更 Runtime、Model、Platform 或配置框架。

## 原 Gemini-NOS 对照

查阅同工作区 Gemini-NOS-Repo-All 下 Gemini-NOS/products/box-router/product.yaml 的 required、optional 和 disabled，以及 src/product/nos_product_main.c 的 select_product_deployment。产品裁定部署集合。另查 gemini-nos-components/components/router/RibMgr/manifest.json 的表生产者声明与 src/rib_mgr.c 的 ribmgr_init，业务掌握表和私有状态初始化。Rust 只借用职责划分，继续使用 Cargo、业务构造函数和显式类型。没有移植加载机制或注册框架。
