# RS-T32.1 管理面审计

基线 da47470。以分发和业务分支为准，含旧 help 遗漏的 no interface NAME。见[全量清单](RS-T32-command-migration.md)。没有独立的 restore 命令。读 Startup、save、rollback 和启动恢复各有不同语义。

|路径（相对 crates/syscomp/management/src）|基线行为|处理|
|---|---|---|
|bin/nos-cli.rs、transport.rs|命令行、TTY 和批输入，UnixStream 上长度前缀 JSON，每次请求包含 id 和 command。客户端按行读取，没有按键补全|保留协议、批输入和超时，交互输入按键处理|
|server.rs、session.rs|Server::run 用 JoinSet 管理连接，产品上限 16。每连接一个 Session，顺序收发，独有 Candidate、base、接口上下文。每条响应后 yield。四会话可并行|沿用，不另设执行池|
|cli/mod.rs|控制字符过滤、split_whitespace、字符串切片 match 和 cfg 分支。help 单独拼接，无统一注册，? 等价 help|统一从注册表解析、提示、帮助及派发|
|cli/config.rs、running.rs|begin/edit/update/commit 和 rollback，with_running 下查看版本、覆盖和历史。磁盘操作使用已有信号量和 spawn_blocking，启动时恢复并校验|替换分发和版本解析，保留事务、存盘、显示和冷启|
|cli/interface.rs|重复匹配接口子模式，解析 MTU、CIDR，调用 Candidate。查询依赖 Query 报告、all/get|把命令和操作迁入 nos-interface，复用模型名称校验|
|cli/route.rs、path.rs|静态增删再次按位置取参数，构造 Prefix、StaticRoute。RIB 查询使用 report、statics、all/get|迁入 nos-route，共用路径显示|
|cli/forwarding.rs|第二次匹配 fib/forwarding 与字符串选项，读取报告与已确认路径|迁入 nos-forwarding，按枚举集合校验|
|products/router/src/product.rs|创建并注入 Configuration、Queries、产品身份、路径，配置 Server 和 Runtime，未实现业务命令|零改动|

旧的命令前缀、参数个数、帮助及二次匹配分散在多处。合法性错误可能到 Candidate 或模型阶段才出现。现有 Query 及 Config Center 已具备所需能力。只新增命令声明、模式筛选、强类型解析、注册冲突检查和交互补全。诊断边界见 [PlatformView](RS-T32-platform-view.md)。

## 原工程参考

读取相邻工作区 gemini-nos-components 74dcd379 的 components/network/HostRouteMgr/cli/HostRouteMgr.cli 及 components/syscomp/CliMgr/src/climgr_service_invoker.c。示例按 syntax、help 和 mapping 绑定服务，调用端将解析结果放入请求字段。Gemini-NOS f3be2a69 的 tools/product/cli_catalog.py 和 tools/runtime_bundle/runtime_bundle.py 校验产品目录与包身份。沿用业务持有声明、选配决定可见性、执行端接收解析值的分工。Rust 通过 Cargo feature 和静态注册完成，未移植目录编译、服务映射和消息系统。未调查原工程 V32。
