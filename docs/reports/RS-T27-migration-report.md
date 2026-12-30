# RS-T27 接口与回归迁移

## 迁移起点

原生产类型名为 nos_management::Running，产品以 ProductConfig 等名称引用。它包含 Interfaces 的 BTreeMap 和 Routes 的 Vec。4bd5b07 的 Config<C> 用 watch 发布 Arc 快照。snapshot 和 watch 克隆的是共享指针，begin 及快照回滚才深复制聚合值。commit 调用聚合 Validate，路由检查需遍历并维护去重集合。会话用全局版本拒绝任何并行提交，成功后再次 begin，管理层只保留最近一次快照。回滚前比较全体 Candidate 与快照。配置通知没有变化键，任意版本发布都使投影消费者重新读取所属业务。旧 CLI 的 diff 将两份全量配置转成行集合。

迁移前先在 4bd5b07 的独立归档上构建，记录 before/host、tree、lines、resources、topology.log、model.csv 和 lab.log。原始证据随 649a0ee 提交。before/model.csv 无表头，各列为每表行数、轮号、Begin、编辑、Commit、Save、恢复及文件长度，耗时单位 ns。两种模式均含 1000 和 10000 路由。总工作区 src 行数为 10843，旧探针进程最大 RSS 为 593196 KiB。详细对照见[性能报告](RS-T27-performance-report.md)。

## 生产调用映射

|原路径|替代入口|边界|
|---|---|---|
|platform/config 的 Config、Snapshot、Transaction|ConfigTables、ConfigCenter、Running 读作用域、Candidate|不再导出聚合管理器|
|product.rs 构造业务聚合和投影|Configuration::product、两个 typed handle|Startup 先于业务启动，Product 不读写行|
|Interface 投影及 reconcile|InterfaceConfigTable，String → Settings|admin、mtu、addresses 保留，同时保留 Linux 写入和恢复判定|
|Route 投影、select|StaticRouteConfigTable，StaticRoute → ()|规范化 Prefix 与网关联合唯一。换网关在同一候选删除再新增。不同网关可并存|
|management/lib、session 连接快照|连接内 Option<Candidate>|退出、断线或 abort 释放。提交失败继续编辑|
|cli/interface、route 直接改集合|update、edit|按键处理，接口的地址列表仍属单行|
|cli/config 全量版本冲突、previous|commit、history、rollback_previous、rollback|不同键可独立提交，同键按实际原值判定，回滚仍通过中心|
|旧 persistence、管理磁盘操作|startup、save、离线转换器|保留原子替换和目录同步，阻塞闭包持有许可|

显式 show running-config、show candidate-config、show configuration diff 仍按请求遍历表并构建显示行。show startup-config 建立独立只读检查实例。Save、Startup、首次同步和溢出重建也是全量路径。正常提交、通知和历史回滚只处理相关键。业务订阅保留内存输入，Interface 对账、Route 排序和 RIB 计算、Forwarding 核对仍可能遍历整个运行态。这些成本在分段探针中单列。

## 测试迁移

|原用例或工具|等价验证与证据|
|---|---|
|config.rs 的 begin、取消、归属、并发读者、验证后竞态、回滚、关闭|同名集成测试改用实际配置表、独立候选和订阅，public.log|
|config_dataflow.rs|successful_commit_precedes_business_and_public_state，验证配置发布先于业务和公共状态|
|Snapshot::value、Transaction::edit 文档负例|Running::with_entry 不能修改借用、Candidate::cancel 后不可使用。check-linux.py 只对这两组契约归一化，保留测试计数和名称差集检查|
|persistence.rs 格式、并发、故障、临时文件|Format 2 实例夹具与原故障注入，history/verify.log、tables.log。旧格式在 conversion.log 单测|
|router/tests/model、接口、路由、转发与规模工具|通过测试专用 fixture 和配置句柄驱动，保留启动、订阅、转发及外部所有权断言|
|interface-check 原重复提交触发重试|幂等提交无通知，显式变动及回滚验证应用。另由 product.py 与 soak.py 验证设备出现后无需额外提交|
|management-check、management-test、verify_router|真实 UDS 及产品冷启，检查独立键合并、冲突保留、损坏拒绝和退出|
|t18-compare、t19-startup|历史文件先离线转换再进入新程序，源字节保留|
|core/config、core-soak、perf_lab、t23 示例|改用强类型表操作与真实冲突。tools/t23/legacy.rs 和 tools/t27/legacy.rs 仅注入历史源码归档|

新增加的 config27.rs 用真实模型检查百万行访问次数、Changes 确认、重新同步和 Closed。scripts/t27.sh verify 汇总机器判据。初次 CI 52710450669 的 workspace 步骤失败，本地比对发现删除旧类型时丢失两条编译负例，9606436 已补齐。失败运行保留在 GitHub，未用跳过历史检查的方式处理。
