# RS-T17 装配与生命周期验收

[生成器](../../prototypes/rs-t17/build/src/lib.rs) · [装配试验](../../prototypes/rs-t17/tests/build.py) · [原始输出及生成代码](../../prototypes/rs-t17/evidence/build.log)

方案 A 的声明式宏依赖调用点提供路径，方案 C 的链接注册需解决段保留、异构所有权和传递依赖误收集。两者只作分析。本次实际运行方案 B，详见[原型说明](../../prototypes/rs-t17/README.md)。

业务包用共享 announce.rs 发送 cargo::metadata，Product build.rs 调用 Rust nos-build。生成器通过 DEP_* 取直接依赖标记，通过 toml 解析别名与 Workspace 继承。Cargo 决定 Feature 和目标条件。构建期不递归运行 Cargo，正常依赖树排除 nos-build。旧 build/generate.py 已删除，Python 只用于外部验收。

|Linux 产品|入口及配置|实测|
|---|---|---|
|Edge|Interface、Route|普通 Model 无入口，Windows 条件的 View 排除|
|Full|Interface、Route、Forwarding、PlatformView|Route 使用别名，关闭默认特性移除 Forwarding，View 仅 Init|

临时移除直接 Interface 后，View 仍使其参与编译，但 Prepare 拒绝缺表。重复 links、非法标识符、错误 after、依赖环、函数缺失均拒绝。恢复清单后生成文件逐字相同。离线测试依赖预取缓存。未验证 Windows 执行、多个版本共用 links 或同包跨目标多别名。

全部 Init 后 Prepare，再将唯一写权 move 到任务。启动成功与收到首条 FIB 分开观察。Route 和 Forwarding 通过包内 after 表达实际资源顺序。停止时 Forwarding、Route、Interface 逐个通知并 join，名称仅用于无依赖约束时排序。默认产品期限 2000 ms，超时试验设为 100 ms。

[常规启停和故障](../../prototypes/rs-t17/evidence/process.jsonl)覆盖两种信号、Init、部分 Start 和任务返回错误。[独立子进程](../../prototypes/rs-t17/evidence/stop.jsonl)覆盖提前正常返回、Panic、可取消挂起和阻塞。阻塞负例两次均由外部强杀，cleanup=false，未计为资源清理成功。
