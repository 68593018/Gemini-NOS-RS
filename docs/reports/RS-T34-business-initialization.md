# RS-T34 业务初始化与扩展成本

## 准备阶段

|入口|外部依赖|业务内部动作|提供给外部|
|---|---|---|---|
|[Interface](../../crates/network/interface/src/lib.rs) Manager::prepare|接口 ConfigTable 引用、Linux socket 工厂|订阅 256 键，创建默认表，读写对一起交原 new，初始化观察和重试集合|Manager、Query，新增 reader 仅借读|
|[Route](../../crates/router/route/src/lib.rs) Manager::prepare|静态路由 ConfigTable 引用、watch::Receiver&lt;Input&gt;|订阅 256 键，create_rib 在私有目录注册有序与前缀能力，原 new 初始化发布视图|Manager、Query，复用 reader 和 subscribe|
|[Forwarding](../../crates/router/forwarding/src/lib.rs) Manager::prepare|带 RIB reader 和 Status 的输入、Linux socket 工厂|create_fib 使用独立目录和 Trie，原 new 初始化协调状态，数据订阅容量 256|Manager、Query，新增 confirmed_rows 核对版本、Ready、撤回、安装结果和 FIB 行数|

准备只构造对象。Interface、Route 新增 Subscription(ConfigError) 以保留底层诊断。两个低层工厂和三处 new 保留给测试、历史调用和显式注入。Product 不接触写句柄，业务内部仍由 Manager 串行写。配置订阅的首次 resync、版本校验、watch 关闭语义和数据恢复路径均沿用已有实现。查询继续在对应业务执行。confirmed_rows 只在已选定初始 RIB 时调用，Product 另核对 RIB 行数。该方法仍读取应用报告，不能保证多次读取具有同一时刻的状态。

[故障测试](../../products/router/tests/assembly34.rs) 先拒绝无效 Startup，再对同一配置重复两次准备，检查准备时没有任务。先启动下游，令 Linux 工厂返回错误，观测 Route 等待、Forwarding Lost。随后 Interface 初始化报错，Route 转为 Waiting(Stopped)，RIB 为空，FIB 不宣称确认。向下游发停止并等待两个任务退出。产品自身的信号和资源回收由 namespace 回归另测。

## 将来接入 OSPF 的最小改动

1. 在 workspace 增加领域 Model 和业务包，更新依赖检查及选配预期。Model 仅定义公共类型、TableSpec 和校验，依赖 Contract。私有邻居、定时器、LSDB 和索引由业务管理，按需要选择 Storage。
2. 在业务导出准备入口，接入接口 reader 与同步通知。按需注册配置，复用统一 Candidate 和 Startup。查询方法与声明式命令在业务包实现。
3. 产品清单选择依赖和对应 Management feature。Management 在 Configuration、Queries、CLI registry 中加入必要的条件字段与显式注册。
4. Product 仅组装上游、转交 Query、管理任务退出和错误。以下是扩展示意，未添加任何协议实现。

```rust,ignore
let (ospf, ospf_query) = ospf::Manager::prepare(
    &config.ospf, iq.reader().clone(), iq.subscribe()
)?;
let (stop, stopped) = oneshot::channel();
let job = tokio::spawn(ospf.run(stopped));
// 产品停止阶段，在关闭管理入口之后、停止 Interface 之前
clean &= finish("OSPF", stop, job).await;
```

示例只覆盖独立观察和查询。若协议要向 Route 提供候选路由，还须单独定义双方的强类型输入合同和选路语义。现在的静态路由接口没有这样一条路径。新产品还需更新 feature 测试、配置兼容、故障和拓扑检查。Product 无需了解协议表数量、索引、写者或算法参数。
