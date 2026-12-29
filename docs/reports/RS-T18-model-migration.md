# RS-T18 模型与配置迁移

|旧路径|新归属|边界|
|---|---|---|
|nos_model::interface|nos_model_interface|Address、Settings、Interfaces、State、InterfaceTable 和原校验|
|nos_network::interface_status|nos_model_interface::status|Interface 与 Route 共享 Application、SyncState、Report。Interface 延续原公开导出|
|nos_model::route|nos_model_route|Prefix、StaticRoute、Routes、NextHop、Source、Entry、RibTable。原文件逐字迁移|
|nos_model::forwarding|nos_model_forwarding|Confirmed、FibTable 复用 Route 的 Entry、Prefix|
|nos_model::Running|nos_management::Running|仅服务端导出，按 interface 和 route 选择字段|
|nos_model::fixture|products/router/tests/fixture|Number、Numbers 仅供跨包测试|

接口标识沿用原类型。Forwarding 的应用结果、错误与统计由 Query 暴露，私有协调状态与内核快照仍在业务包内。Route 的 View、决策集合、watch 通道仍由 Route 管理。原 Forwarding 生命周期测试作为 Route 子模块访问私有 View。迁移后在 nos-route 的 test-support 特性下提供不透明 Publisher 和 channel、signal，只有 Forwarding 的开发依赖启用该特性。事件顺序、版本写入和断言沿用原测试。常规产品依赖不启用测试注入。

## 配置兼容

Management 服务端与 Router 都需要同一份强类型 Config。临时将产品聚合类型置于已有服务端包可避免 Product 反向依赖或另建聚合包。字段名、顺序、serde 拒绝未知字段、各域 Validate 调用顺序与版本协议保持原样。候选、事务、回退、持久化、启动加载及投影仍使用原 Platform API。RS-T23～RS-T27 再处理独立配置表等工作。

在 b1b9607 的干净工作树构建旧版 Router，用 CLI 提交两个接口、两个地址和三条静态路由并执行 save。新旧程序分别冷启动读取[同一份 427 字节文件](evidence/RS-T18/startup.bin)，核对版本 1、逐字相同的 Running、两个域、RIB/FIB 五行和 Linux 路径。两次退出后文件字节均未变化。[日志](evidence/RS-T18/startup.log)记录 SHA-256、CLI 输出和确认状态。复现入口为 scripts/t18-compare.py 的 startup 模式。
