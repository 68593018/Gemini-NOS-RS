# RS-T27 业务设计

## 装配与所有权

路由产品从环境读取历史预算，并在启动任务前调用 Management 的 Configuration::product。该函数依特性调用各业务的 register_config，传递历史限制并在 ConfigTables::startup 的初始化阶段安装容量校验。有效长度按表长加候选中的净增减计算，跨会话并发新增也会在提交锁内重新校验。接口上限 1024，静态路由上限 16384。模型探针和离线检查使用 Configuration::open，跳过 CLI 规模约束，保留行校验。实例的目录和类型在恢复后固定，业务和会话均只获得所需的强类型入口。

|所有者|输入和职责|可写目标|
|---|---|---|
|Interface Model|String、Settings、Admin、Address，名称和 IPv4 属性校验|无|
|Route Model|Prefix 规范化，StaticRoute 校验和去重|无|
|Interface、Route|各自声明 BTreeMap 的持久化注册和业务界限，消费变化|本业务计算输入和运行态表|
|Management|解析、候选编辑、提交、查询与保存调度|连接私有 Candidate|
|Config Center|冲突、验证、Undo、历史、版本、订阅、持久化|唯一 Running 及其 Startup|
|Product|实例装配、依赖顺序、资源预算与关闭|生命周期|

Platform 使用 TableSpec 和 Storage 契约。Model 分域维护，Management 通过句柄访问，产品无行编辑逻辑。依赖见证据 tree 与 history/trees。Data Core 与契约未改。

## 编辑与发布

进入配置模式只分配空候选。update 用同一次读取建立 Original 并对该键当前候选值应用编辑，避免先读取再建基线的竞争。commit 在公共锁内过滤已达目标的变化，逐键检查原值，校验叠加后的最终视图，按 RS-T24 的 Undo 顺序应用。失败保留候选，成功清空；有效提交登记历史和订阅，释放锁后唤醒。无变化提交不产生新版本。冲突粒度为整个接口或完整静态路由键，同接口修改不同属性仍可能冲突。当前模型允许暂时不可达的网关，因此没有引入要求网关已连通的配置约束。

历史保留已提交变动的逆向数据。rollback_previous 在保护下检查可选的预期当前版本，rollback 按指定目标合并逆向变化并重新校验。目标早于可达范围时返回错误。历史键预算按变化累计，单次超预算会形成无法跨越的回滚边界。重启仅恢复已保存版本。

## 业务与故障

两业务先 Resync，后续 next_with 按合并键更新有序输入，删除键移除。回调只处理内存。Overflow 丢弃过期输入后完整同步。输入只从订阅构建，无法接受配置写入、提交或保存，丢弃后可重新生成。业务之间应用时序独立。接口状态继续通过原公共表发布，Route 同时订阅实际状态并全量计算 RIB，Forwarding 保持全量对账、路由所有权和核对逻辑。

Changes 返回时已经确认。设备缺失或写入失败后 Interface 在报告中标记 Failed，并对仍需处理的失败意图安排 500 ms 的重检。运行态外部漂移保持原所有权规则。配置消费 Closed 或不可用时结束该消费路径并报告 ConfigClosed，重新装配需首次同步。业务错误不触发隐式配置回滚。诊断和验收分别检查配置版本、RIB、FIB 与实际内核结果。

显式 Save 通过 spawn_blocking 执行。Management 的磁盘许可由阻塞闭包持有，连接退出不会提前释放，服务停止后等待已启动的操作。中心内部仍串行化 Save。序列化期间读锁会阻塞提交，文件写入与目录同步在读锁之外。详见[持久化迁移](RS-T27-startup-migration-report.md)。
