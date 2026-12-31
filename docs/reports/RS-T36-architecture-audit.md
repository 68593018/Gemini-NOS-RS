# RS-T36 架构裁决核查

原文以 [T0 已确认列](../architecture/architecture-decisions.md)、[路线图](../development/roadmap.md)、[T16](RS-T16-architecture-decisions.md) 与 [R1/R2](RS-T30-R1-architecture-decisions.md) 为准。下表节录方向，T 号对应[任务和验证索引](RS-T36-task-traceability.md)。路径相对 crates，P 为 platform/src，产品为 products/router/src。方向保留不等于已交付。

|RS-AD|原方向|实现 / 核查|落实及限制|
|---|---|---|---|
|01|单仓 Workspace|根 Cargo.toml，T18/34 依赖检查|落实，11 包|
|02|Tokio|产品 main.rs，T15.1 调度追踪|落实，无自研调度器，阻塞仍需隔离|
|03|单进程多任务|product.rs，T14/35 启停|落实，单一故障域，CLI 另进程|
|04|升级保持连续|产品停机路径、T16 残留实验|目标保留，无无损升级|
|05|私有状态、显式依赖|三个 Manager::prepare，T34 assembly34|落实，旧工厂仍可混配|
|06|类型数据驱动|InterfaceTable→RibTable→FibTable，T29–31 回放|落实，各表异步收敛|
|07|表共享、动作有接收方|P/data、product.rs watch 和 oneshot，T14|落实，无跨域原子读|
|08|关键退出可见、受控恢复|product.rs join、Forwarding::run，T30 ACK|部分，未统一自动重启|
|09|产品裁剪|Management Cargo.toml、产品依赖，T34 selection34|库和命令落实，固定 Router|
|10|设备及实例作用域|P/data 目录、Linux netns，T19/T16|实例隔离部分落实，无 VRF|
|11|Linux 归平台、硬件隔离|P/linux，T9 命名空间|Linux 落实，HAL 暂无|
|12|节点内共享、按需复制|P/data，T16 部署|盒式优先，分布式暂缓|
|13|HA 和 ISSU 协调|产品启动、T16 强杀|未实现，不能推定接管权|
|14|通用 Platform|P 与 contract，T8/T18 依赖审计|落实，无网络业务模型反依赖|
|15|强类型共享与独立后端|P/data/{shared,storage,patricia}.rs，T19–22|落实，唯一写者、读锁争用|
|16|配置三态与应用分离|P/config/tables.rs，T23–27|落实，Save 显式，历史有界|
|17|批次、版本、恢复|P/data/subscription.rs，T3/4/25/30|落实，同键合并、溢出重扫，不保事件|
|18|控制与转发分开|P/linux，T16 topology|内核数据面落实，控制协议收发未交付|
|19|Rust 强类型安全 API|根 lint、T19 编译反例|落实，回调与模型仍需可信|
|20|分阶段验收|T7、16、35 矩阵|持续执行，M3 待审|

|RS-ADJ|原方向|代码与验证|落实及限制|
|---|---|---|---|
|10|声明式 CLI|syscomp/cli，T32 39 输入|落实，语法有限|
|21|多核、默认 current|main.rs，T15.1 双核、T35 并发|落实，四核未验|
|22|下一跳结合通用 Patricia LPM|router/route/src/select.rs resolve，[T28](RS-T28-prefix-query-report.md)、T29 impact.rs|部分，通用 LPM 已有，实际最长直连仍扫描|
|23|增量、直连和本地、无常驻内核副本|model/router/route Source、forwarding kernel.rs，T30 V30|部分，Connected 已观察，Local 只在内核和本地地址判断，后续 33 保留现边界|
|24|多 Storage、查询分层|P/data，T20–22 差分|三种落实，HashMap 加有序索引暂缺，见 T22 L10|
|25|接口增量与全量恢复|network/interface/src/reconcile.rs，T31 回放|落实有缺陷，V32 FAIL|
|26|保持并发机制|P/data/shared.rs，T35 四读|落实，写尾保留|
|27|确认、失败和未知分开|forwarding/src/lib.rs unknown、T30 ACK|部分，注入不等于真实撤回拒绝，无持久化三态|
|33|静态依赖成功 ACK，RIB/FIB 独立|Manager::chunk，T30 内核独立复核|落实，常态静态单键不 dump，直连及恢复另计|
|34|平台只做基础动作|P/linux/route.rs，T30 变更审查|落实，归属判断在 Forwarding|
|35 A|Linux 路由位置独占|kernel::path，R1 反例|部署约束，违规写者无法防御|
|36 A|已确认路径直接 Replace|Operation::send，R2 ACK|落实，不校验旧创建者|

### 业务边界

[真实依赖](RS-T36-version.md) 与 T18、T32、T34 验证一致。Crate 即边界，无 Component 层。独立 Contract 被各域 Model 和 Platform 平行引用，Forwarding Model 复用 Route Model。业务自选 Storage、自建表和订阅、定义 Query。Product 仅连接与监督，仍观察版本和行数。Management 调业务 Query，RIB/FIB 按实时后继分页，见 [T33](RS-T33-pagination-design.md)。[T17 六项](RS-T17-architecture-decisions.md) 限原型，自动生成装配、nos-build 和统一生命周期没有成为产品前提。生产使用显式连接。

未取得 ADJ 其余编号的正式逐号原文，不补编 01–09、11–20、28–32，也不把 T31 提及的 37 当作裁决。T15.1 临时映射以 T16 为准。未发现重大反向依赖。请审核 ADJ-22、23 的阶段完成边界。若要求补齐，最小建议分别为只在 Route 直连集合复用前缀查询并验证歧义出口，以及先界定 Local 键冲突与 Linux 自动生成项确认范围，再评估 Model 与两业务的最小增量。未授权实施，无平台改动。
