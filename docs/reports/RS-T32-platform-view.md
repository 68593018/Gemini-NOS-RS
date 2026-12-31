# RS-T32.5 平台只读边界

现有平台诊断类命令只有 show version 与 show system status。前者输出产品提供的 identity。后者顺序读取配置版本、产品标识以及选配业务同步摘要。平台自身没有独立的实时资源查询命令。本次明确现有只读入口，新增 PlatformView 类型、Crate、采集器和公共方法数均为零。

|信息|只读来源|边界|
|---|---|---|
|产品版本、启动信息|Management::with_identity 装配的字符串|读取时只克隆文本，不返回 Product 或 Runtime|
|Running 版本|Configuration::version → ConfigCenter::with_running → u64|闭包只取版本，返回后才调用业务|
|配置、历史和候选差异|Config Center 的 Running、commit_info、history 和会话 Candidate|保留原有配置显示和持久化路径|
|Interface 状态|nos_interface::cli::show 调用 Query::report|应用状态仍由业务解释|
|RIB、FIB 和下发|nos_route::cli::status、nos_forwarding::cli::status 及各自 Query|Ready 只反映观测，参见 T31 V32|
|任务退出、表版本、订阅、资源|已有产品生命周期日志、业务读句柄版本、测试夹具和 /proc|没有对应 CLI 请求，不增加访问接口|

各来源是依次读取的独立观测，不能推断为跨业务原子快照。没有持锁调用跨业务 Handler、提供通用表句柄或创建状态副本。完整业务显示仍有原来的遍历成本。核对 [Management 分发](../../crates/syscomp/management/src/cli/mod.rs)、[配置入口](../../crates/syscomp/management/src/running.rs)、[依赖审计](../../scripts/check-workspace.py) 和原始日志 final/functional、boundary。
