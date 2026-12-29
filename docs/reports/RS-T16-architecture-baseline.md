# RS-T16 M2 架构与工程基线

审查对象为 [03260db](https://github.com/68593018/Gemini-NOS-RS/commit/03260dbc42f26794683c5327119b06af28661414)。T16 仅补验收脚本、CI 和文档证据。产品、业务、工具 Rust 源码和锁文件保持不变。[基线记录](evidence/RS-T16/baseline.log) · [工程回归](evidence/RS-T16/verify.log)

## 阶段成果

- [M0 / T0](RS-T0-summary.md) 建立单仓、Rust stable、Edition 2024、resolver 3、统一脚本、双架构 CI 和安全边界。原单库拓扑在 M2 经 T8 扩展。
- [M1 / T1～T7](RS-T7-summary.md) 交付类型化表、所有权访问、批处理、变化集合、配置事务和持久化。以已知限制关闭，保留争用和长尾观察。
- M2 从 [T8 分层](RS-T8-migration-report.md)、[Linux Access](RS-T9-summary.md) 到 Interface、Route、Forwarding、Management 和 Router 联调。T15 发现的 V35 已由 [T15.1](RS-T15.1-root-cause.md) 解释并关闭。实测闭环见[验收矩阵](RS-T16-verification.md)。

## 编译边界

下表列本地普通依赖的并集，包含可选边。实际组合见 [Feature 树](evidence/RS-T16/features.log)。check-workspace 同时检查开发与构建边。

|成员|直接本地依赖|职责与裁剪|
|---|---|---|
|[Contract](../../crates/contract/src/lib.rs)|无|TableSpec 与 Validate，零外部依赖|
|[Platform](../../crates/platform/Cargo.toml)|Contract|通用数据、配置、可选 linux-access。无网络业务模型依赖，默认不引入 Netlink|
|[Model](../../crates/model/Cargo.toml)|Contract|网络类型和统一 Running 组合，按 interface、route、forwarding 和配置域选择|
|[Network](../../crates/network/Cargo.toml)|Model、Platform|默认无业务。route 可脱离 Linux Access，interface 和 forwarding 启用 Linux Access，forwarding 依赖 route|
|[Management](../../crates/management/Cargo.toml)|Model、Platform、Network|client 独立，server 可不带 Network。按域编译命令和 Query 依赖|
|[Router](../../products/router/Cargo.toml)|Management、Network、Model、Platform|唯一产品装配入口，显式选入三个业务域。当前发布组合固定，尚无任意产品组合生成器|

## 控制到转发

1. [Product](../../products/router/src/product.rs) 读取私有目录的 Startup，缺文件从空配置启动，异常文件报错。创建唯一 Config 和三张表，向各 Manager 注入对应写句柄及上游只读句柄、状态、配置投影或 Linux 连接工厂。Management 得到 Config 和查询能力，不持有业务表写权限。
2. CLI 通过本地 UDS 连接，候选配置按会话隔离。[Config](../../crates/platform/src/config/mod.rs) 验证配置、检查归属及基准版本，发布共享 Running 快照。一次 Commit 可以包含接口和路由。业务异步应用，Rollback 复用一份前态。Save 保存 Running，校验编码往返、临时文件同步、rename 和目录同步，保留目录同步不确定性的错误。校验和不提供来源认证。
3. [Interface](../../crates/network/src/interface/mod.rs) 持有接口表写权，经 Platform 配置链路和地址，监听并校准 Linux 状态。失同步时下游必须结合状态判断表有效性。[Route](../../crates/network/src/route/select.rs) 从活动接口形成直连，检查下一跳是否本地、可达、有歧义，按最长直连前缀解析。直连优先，静态同目的按网关数值选择。当前无独立 Local 类型。
4. [Forwarding](../../crates/network/src/forwarding/mod.rs) 订阅 RIB，核对 Linux main 表与接口，维护进程内所有权。直连由 Linux 自动形成，静态带 protocol 242、metric 4242。当前变更采用精确删除和排他新增。仅发布经 [内核快照](../../crates/network/src/forwarding/kernel.rs) 确认的路径，FIB 覆盖受支持的 IPv4 单路径子集。报文由 Linux 转发。平台之外无直接 Netlink 依赖。
5. [Router 入口](../../products/router/src/main.rs) 创建单进程内唯一 Tokio Runtime，默认 CurrentThread，多线程可选 1、2、4、auto。四个 Manager Task 及会话由 Tokio 动态调度。Management 的 JoinSet 收齐会话，Product 按 Management、Forwarding、Route、Interface 顺序发停止请求并逐项 Join。在 Runtime 存活时检查计数归零，最后同步销毁并等待阻塞任务。无跨进程监管、自动接管或 HA。

### Data Core 不变量

[Table](../../crates/platform/src/data/mod.rs) 绑定规格、键和值，Storage 的实际后端为 HashMap。[共享层](../../crates/platform/src/data/shared.rs) 用 Arc 和每表 RwLock，单一写句柄、可克隆读句柄。回调内不能等待或重入。批次在同一写锁下按序应用，逐项结果可失败，不能当作配置事务。跨表没有统一原子快照，须核对配置代次、上游版本和 Ready。

[订阅](../../crates/platform/src/data/subscription.rs) 传递版本区间和去重变化键，读者重读当前值。初始化、容量溢出、版本回绕要求 resync，慢读者独立恢复。Product 的两级输入订阅容量各 256。可增量通知与业务算法是否全量计算是两个独立问题。

## 实际规模

按 [脚本](../../scripts/m2_inventory.py) 读取指定 Git 树，详见[逐文件统计](evidence/RS-T16/files.csv)和[汇总](evidence/RS-T16/inventory.log)。有效行口径为非空且行首去空白后不以 Rust 双斜线或脚本井号开头，包含括号、属性、内联测试及条件诊断。没有进一步扣除块注释或字符串。src 不能直接换算为生产逻辑行数。排除 target、历史证据副本、清单和本次新增验收代码。

|范围|物理行|非空行|有效行|
|---|---:|---:|---:|
|Contract src|18|16|9|
|Platform src|2607|2433|2136|
|Model src|408|380|372|
|Network src|1906|1873|1837|
|Management src|1011|999|990|
|Router src|518|502|494|
|以上 41 个文件合计|6468|6203|5838|
|集成测试 11 文件|1888|1793|1780|
|tools 15 文件|4099|4049|4023|
|scripts 50 文件|4712|4294|4251|
|CI 工作流|60|58|58|

## 依赖、许可证与 unsafe

[锁定清单](evidence/RS-T16/dependencies.csv) 逐项列名称、版本、声明许可证、Rust 版本、双目标选择、来源与校验和。按包名和版本去重，44 个外部条目。[ARM64](evidence/RS-T16/aarch64.tree) 和 [x86_64](evidence/RS-T16/x86_64.tree) 的 Router 普通和构建依赖各 40 个，排除 wasi、两个 windows-link 和 windows-sys。直接外部依赖集中于 serde、serde_json、Tokio 和可选 rtnetlink。Linux Access 复用 Netlink 报文和 TokioSocket，详见 [T9 依赖评审](RS-T9-dependency-report.md)。

|Cargo 声明表达式|锁定条目|
|---|---:|
|MIT OR Apache-2.0|25|
|MIT|13|
|BSD-2-Clause OR Apache-2.0 OR MIT|2|
|Apache-2.0 OR MIT|1|
|Unlicense OR MIT|1|
|(MIT OR Apache-2.0) AND Unicode-3.0|1|
|Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT|1|

没有缺失声明的第三方包。unicode-ident 的组合表达式含额外 Unicode 条款，发布时需单独复核通知材料。此处仅盘点包元数据，未开展分发合规认证或更新 RustSec 审计。

六个成员均继承 workspace unsafe_code=forbid。自有 Rust 源码、集成测试及 tools 中 unsafe 单词命中为 0，默认和全特性构建均通过。该结论不延伸至第三方依赖及宏展开后的全部实现。
