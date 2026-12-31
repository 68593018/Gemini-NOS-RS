# RS-T34 选配边界

[产品清单](../../products/router/Cargo.toml) 保持唯一 nos-router 二进制，生产依赖为 Platform/linux-access、Interface、Route、Forwarding、Management/interface,route,forwarding 和 Tokio。三个 Model 移到 dev-dependencies，运行时业务仍通过各自 Model 获得公共定义。Cargo.lock 未改变。

## 构建口径

[历史脚本](../../scripts/t18-build.py) 对 cargo tree 的 normal、build 闭包做集合断言并构建。16 项分别为 Contract，Platform 最小及 linux-access，三个 Model，三个独立业务，Management 的 client、server、interface、route、forwarding 和三域全开，以及 Router。最小无业务基础是 Platform，最小管理端是 server。client 不引入业务服务器。独立 Route 依赖接口 Model，无需 Interface 运行实例参与编译。Forwarding 依赖 Route 读类型，编译依赖不会自动启动 Route。

[补测](../../tools/t34/features.sh) 对 server 无域、三个单域、三种双域和全开运行 selected_commands_only 和 [selected_startup_tables_only](../../crates/syscomp/management/tests/selection34.rs)。前者查命令解析、帮助和补全，后者验证空恢复无文件写入，显式 save 后逐项比较格式 2 的表头并重新加载。仅启用 Interface 时有 interface.config，仅 Route 时有 route.static，Forwarding 不创建专属配置表。业务 prepare 才建运行表，run 才开始工作，选择管理命令不会创建业务任务。

[负向编译](../../tools/t34/edges.py) 以真实 Router 依赖先做正向控制，再验证错误 reader、错误 ConfigTable、缺少上游和尝试通过 reader 写入。features.sh 还检查 Cargo 拒绝三个未定义的 feature。Management 单开 forwarding 是合法的命令选择，不能将其列为非法依赖。

没有增加最小可运行 Router、单域 Router 或运行时插件。原产品没有这些 feature，不能把库构建解释成多种裁剪版路由器的运行实测。原始记录见 raw/history/selections.log、history/trees、features、edges、minimal 与 assembly。
