# Gemini-NOS-RS 软件总体架构设计说明书

## M3 数据流与进程边界

箭头标明写权、订阅与外部 I/O。虚线是查询或状态通知。表和配置中心都是进程内对象。

```mermaid
flowchart LR
 C[nos-cli 进程] <-->|UDS| M
 subgraph nos-router
 M[Management] -->|Candidate 提交| R[Config Center Running]
 S[(Startup)] <-->|恢复 / Save| R
 R -->|接口配置订阅| I[Interface]
 R -->|静态配置订阅| T[Route]
 I -->|唯一写| A[(InterfaceTable)]
 A -->|Changes / Resync| T
 I -.状态.-> T
 T -->|唯一写| B[(RibTable)]
 B -->|Changes / Resync| F[Forwarding]
 T -.状态.-> F
 F -->|唯一写| D[(FibTable)]
 I -.Query.-> M
 T -.Query.-> M
 F -.Query.-> M
 end
 I <-->|Platform Linux 链路与地址| L[Linux netns]
 F <-->|Platform Linux 路由与 ACK| L
```

Contract 定义表与前缀等约束，Model 提供跨域数据类型，二者均无常驻服务。状态表在 Platform 上实现。Query 封装相应 Reader 和报告。逐表读写与状态发布有先后，跨表无共同快照。

```mermaid
flowchart TB
 P[Linux 进程 nos-router] --> H[main OS 线程 block_on]
 H --> O[Product 监督 future]
 H -->|current| X[运行队列]
 P -->|multi| W[1 / 2 / 4 / auto OS Workers]
 W --> X
 X --> I[Interface task]
 X --> R[Route task]
 X --> F[Forwarding task]
 X --> M[Management task]
 M --> U[会话 tasks]
 U -->|Save| B[Tokio 阻塞池]
```

current 和 multi 互斥，均只有一个 Runtime。多线程下可运行任务可跨 Worker 调度，无业务绑核保证。逻辑业务还包含由会话直接执行的 Query、CLI 函数。四个主任务不能用于推算 Linux 线程总数。

以 [main.rs](../../products/router/src/main.rs)、[product.rs](../../products/router/src/product.rs) 为准。参数解析后创建 Runtime，检查路径、读历史上限、恢复配置，依次 prepare 三域、绑定 UDS、检查环境。先建表和订阅再 spawn Interface、Route、Forwarding、Management。初始全量与状态信号驱动就绪，spawn 顺序不保证完成顺序。启动失败释放已构造对象。信号或关键任务退出后按 Management、Forwarding、Route、Interface 停止并 join，等待会话和阻塞保存，清理受管路径、端点并排空任务，最后释放 Runtime。强杀不能依靠 Drop，排空时间上限不覆盖全部 I/O。见[冷启和故障时序](core-network.md)、[组合及直接依赖](../reports/RS-T36-version.md)。

## M3 直接依赖

Cargo Workspace 使用 edition 2024 和 resolver 3，共十一个成员。Router 在单进程中显式装配四个主任务，使用单个 Tokio Runtime，支持 current 和多线程模式。CLI 客户端独立编译。目录与职责见[工程结构](../reports/RS-T18-crate-structure.md)。

下图省略 nos- 前缀和第三方库，列出全功能产品的直接依赖。Router 选择业务并注入配置与 Query 句柄。

```text
router → management, platform, interface, route, forwarding
management → contract, platform, model-interface, model-route, interface, route, forwarding
interface → platform (linux-access), model-interface
route → platform, model-interface, model-route
forwarding → platform (linux-access), route, model-route, model-forwarding
model-forwarding → model-route, contract
model-interface, model-route, platform → contract
management (server), interface/route/forwarding (cli) → cli-spec
nos-cli → management (client)
```

### Data Core 公共表
默认后端仍为 HashMap。RIB 和 FIB 选择通用 Patricia Trie，详见[详细设计](data/RS-T22-data-core.md)。需要有序访问的所有者可显式选用标准库 BTreeMap，复用现有读写句柄、版本与订阅。详见 [BTreeMap 接入和边界](../reports/RS-T20-storage-report.md)。

每个可信实例在初始化时建立独立 Tables。业务所有者选定后端、注册表并独占 Writer。消费者声明所需能力，统一检查成功后缓存只读句柄。目录冻结后可立即释放。普通访问和订阅直接复用 M1 的表、锁、版本与通知槽，私有表无需注册。Router 显式接线，RIB/FIB 各用独立短期目录，接口直接使用 share_table。

参阅[目录与初始化](../reports/RS-T19-public-table-directory.md)、[读取及订阅 API](../reports/RS-T19-reader-subscription.md)和[后端扩展指南](../reports/RS-T19-storage-interface.md)。

### M2 已确认的设计方向

Product 创建 Tokio Runtime，指定配置恢复参数，显式连接依赖并组织启动退出。Interface、Route、Forwarding 分别在 Manager::prepare 中创建运行表并保留唯一写者。三个 Model 仅作为 Router 测试和示例的直接依赖。见 [RS-T34 装配与生命周期](../reports/RS-T34-assembly-design.md)。业务使用普通 Rust 对象和 Tokio Task。Contract 定义最小契约，Model 定义公共业务类型、表规格及配置规则。私有运行状态留在业务内部。Platform 承担通用数据管理与可选 Linux 适配，保持对业务模型无感知。

各业务 Crate 拥有业务查询语义。Management 调用业务 Query API，避免绑定业务表的存储布局。查询可直接调用普通方法，无须统一 Query Trait、任务转发、Actor 或服务注册。允许的依赖方向与已用依赖分开管理，见[依赖检查](../../scripts/check-workspace.py)。

### Linux Access

Platform 内部的 linux-access 特性提供 Linux 接口、IPv4 地址与单路径路由读写、组播事件和 ip_forward。调用方控制命名空间、运行时及退出。请求和订阅各占用一个独立 socket，无后台 Task。事件可能重复或丢失，初始读与事件不构成原子快照。失同步后调用方重新订阅和查询。Linux ifindex、协议号与表号仅描述内核对象。业务状态、配置编排、下一跳解析和路由优选留给各业务 Crate。详见[连接与错误契约](../reports/RS-T9-design.md)。

### Interface 业务

Linux 上启用 nos-interface 引用 nos-model-interface 与 nos-platform/linux-access。Model 通过 Contract 定义 Interfaces 校验与 InterfaceTable。Interface 的单个 Manager Task 消费最新 Running Config，串行修改并观察链路和地址事件，按差异发布状态。接口名关联配置，ifindex 仅为运行属性。外部漂移可见于应用结果，独立模式下可重复提交恢复，统一事务下需接口域变化或重启。删除只针对本次运行中有新增成功依据的 IPv4 地址。

订阅者从 ReadHandle 消费变化集合，使用 Query::report 检查同步有效性。失同步时撤回公共表行并重建两个 socket。Management 依赖 Query 的业务查询语义。测试组装见 [interface-check](../../tools/interface-check.rs)，正式入口见 [产品组装](../../products/router/src/product.rs)。[详细设计](../reports/RS-T10-design.md)。

### Route 业务

Linux 上 nos-route 可以脱离 Linux Access 构建。其依赖为 Model 的接口与路由契约、Platform 数据与配置能力、Tokio。产品在同一配置实例中注册两个域，两个 Task 分别消费配置表订阅。Interface 经 watch 发布状态有效性，Route 同时订阅 InterfaceTable 的变更集合。接口失效时撤回路由，恢复时按最新实际数据重新计算。

Route 独占 RibTable 写句柄。一个目的前缀仅发布一个优选结果，直连优先于静态。Query 分别提供 RIB 和候选解析状态。只读使用方需检查有效性，表版本与配置版本独立。Route 只输出 RIB 和选路状态。[RS-T11 设计](../reports/RS-T11-design.md)给出生命周期、优选规则和一致性边界。

### Forwarding 业务

Linux 上 nos-forwarding 引用 route、nos-model-forwarding 和 Platform linux-access。每个实例的一个 Task 同时订阅 RibTable 和 Route 状态。在 Ready 且版本相符时按变化键协调静态路由，以成功 ACK 更新 FIB。直连按需观察 main。仅 Forwarding 写 FibTable。Query 分别提供已确认路径、应用状态、差异、撤回错误和统计。Route 重启时调用方整体替换表和状态源。

调用者显式控制 ip_forward。实际报文由 Linux 转发。按 RS-ADJ-35 部署独占的路由位置，未知历史行保持不变。跨对象读取最终一致，停止需等待清理结果。详见 [RS-T12 设计](../reports/RS-T12-design.md)。

### Management 与 CLI

[RS-T32 声明式 CLI](../reports/RS-T32-cli-design.md) 使用无外部依赖的 nos-cli-spec。Management 在创建时按选配注册业务 Crate 的命令和 Handler，会话按模式从共享不可变定义匹配、校验、帮助及补全。业务只通过既有 Candidate 编辑配置。show system status 独立读取版本和业务摘要，[平台只读边界](../reports/RS-T32-platform-view.md) 沿用现有访问能力。

[RS-T33](../reports/RS-T33-pagination-design.md) 的完整 RIB 和 FIB 显示由业务按 IPv4 前缀严格后继读取，每页默认 256 条，锁外格式化。调用位置仅保留在当前响应循环。Management 逐帧异步写入，同 id 续帧标记 more，客户端逐批刷新。无跨页读锁、快照或独立查询任务。详见[会话与兼容性](../reports/RS-T33-cli-streaming-design.md)。

独立 nos-cli 通过本地 UDS 连接 Management Server。服务运行在调用方 Runtime，连接数受限，每连接一个会话。管理端在进入配置模式时用 ConfigCenter::begin 创建独立增量 Candidate，Interface、Route 共用一次提交。Running 版本和业务应用分别查询。业务 Handler 通过注入的 Query 完成查询与格式化，管理端随后写入 Socket。管理停止结束会话、等待已进入阻塞调用的磁盘操作并清理自身端点。

UDS 仅服务外部本地管理。优先面向盒式设备，保留未来框式多板卡扩展空间，不引入跨节点协议。业务命令及 Query 依赖跟随特性裁剪。详见 [RS-T13 设计](../reports/RS-T13-design.md)和[命令参考](../user-guide/cli-reference.md)。

### 规划与未实现范围

产品从 Startup 恢复统一 Running，三个业务各自创建并保留唯一写者。正常退出顺序为 Management、Forwarding、Route、Interface。HAL 用于真实硬件适配，M2 暂不建设。历史 T0 目标图不表示现有依赖。

### 延续的限制

[RS-T6.3](../reports/RS-T6.3-summary.md) 与 [RS-T7](../reports/RS-T7-summary.md) 的已知限制仍适用。写入与消费吞吐含义不同，读写争锁和全量扫描会影响尾延迟。订阅保证状态收敛，不保证事件历史。既有分钟级长测不能证明多日生产稳定性。[本次配对复测](../reports/RS-T8-migration-report.md) 只评估重构影响。

## M1 数据核心与历史 API

第一阶段交付 Linux ARM64、x86_64 上可独立构建的进程内 Rust 库。目标是用强类型模型表达配置意图、私有计算和公共状态，让读写权限、版本与恢复行为可验证。以下核心行为沿用第一阶段实现，两个基础 Trait 的定义现已移至 Contract。[架构决策](architecture-decisions.md)中的产品能力按原始规划保留在文末。

## 组成与数据流

平台库位于 `crates/platform`，包名 `nos-platform`，Rust 导入名 `nos_platform`。根模块公开 VERSION、config 和 data。平台库依赖 nos-contract、Tokio sync、Serde 和 serde_json。宿主负责线程与运行时。四个性能示例在 tools 下，诊断特性默认关闭。

```mermaid
flowchart LR
    S[Startup 文件] -->|load| R[Running]
    R -->|begin| C[Candidate]
    C -->|校验及基线检查| R
    R -->|显式 save| S
    R -->|watch 最新配置| B[调用方业务与私有状态]
    B -->|唯一 WriteHandle| T[公共 Table]
    T -->|每槽 Notify| U[状态订阅者]
    U -->|ReadHandle 重读或 resync| T
```

config 和 data 相互独立。上图中的业务由调用方提供。[数据流测试](../../crates/platform/tests/config_dataflow.rs)先把配置 3 改为 9，提交到版本 1。业务任务解除等待前，公共表仍为空。解除后任务把值乘二写入键 1，订阅者收到变化并读到 (1, 18)。元组的 1 是业务显式携带的配置版本，表版本另行计数。提交成功只确认意图发布。

## 强类型表与访问

[TableSpec](data/RS-T1-design.md) 通过关联类型确定 Key 和 Entry，NAME 仅用于标识。Table 持有后端，以规格类型区分同形模型。Storage 静态绑定相同的关联类型，提供精确查找、插入或替换、移除、长度与遍历。默认 HashMap，自定义后端可用 with_storage 移入。键等价关系必须稳定。测试用 Linear 验证替换，未交付第二个生产后端或前缀匹配。

独占 Table 在 get 和 iter 时借用，写入需可变借用。insert 与 update 拒绝时归还输入值，upsert 和 remove 可交还旧值。没有通用 Entry: Clone 要求。[share_table](data/RS-T2-design.md) 消耗原表，创建不可克隆的写句柄和可克隆的读句柄。Arc 维持表生命周期，线程可传递性由类型决定。读者通过短回调借用，不能带出守卫。最后一个强引用释放后表才销毁。

## 单表并发、订阅与恢复

- [批量访问](data/RS-T4-design.md) 中，with_entries 保留请求顺序、重复和缺失，with_all 使用后端遍历顺序。均在一次读锁内返回匹配的版本。apply_batch 在一次写锁中按输入顺序执行，逐项返回 Outcome。拒绝或删除缺失不推进版本，不撤销其他成功项。相同值的普通 upsert 仍计变更，显式 upsert_if_changed 才检查相等性。
- [状态订阅](data/RS-T3-design.md) 要求键可 Clone、Eq、Hash 且与后端等价规则一致。每槽只允许一个消费者，独立持有确认版本、有界不同键集合和 Notify。首次 next 返回 ResyncRequired。resync 持读锁遍历并确认同一版本，调用方用结果整体替换旧视图。
- Changes 取走上次确认后至本批版本的无序键集合。重复写、删除及重插可合并，需重读当前值，缺失表示删除。重读可能更新，不能据此跳过下一批。取走即确认，处理失败应主动全量恢复。新增不同键超限只使该槽持续失步。表版本 u64 回绕使全部槽要求全量。
- 表 RwLock 先于注册表或单槽 Mutex。写入先在注册表内升级 Weak，退出注册表锁后逐槽登记，释放表锁后唤醒。关闭和退订只需注册表锁，未完成的批次可短暂持有槽。等待不持锁，取消未就绪的 next 不会确认变化。Writer 关闭后可排空或重同步，再收到 Closed。已有读者仍可访问表。
- 同步回调、键操作和析构应短小，不得阻塞、等待或重入本表。全量扫描会阻塞写入。写锁内展开导致表中毒，后续操作返回 Poisoned，调用方停止使用并从权威来源重建。读回调恐慌不使读写锁中毒。没有跨表事务、事件重放、自动故障修复或独立状态快照。

## 早期快照配置 API（当前产品见下文 T27）

[配置设计](config/RS-T5-design.md)要求模型具备值语义。Validate 提供只读校验，具体域规则由调用方实现。内部可变性或浅克隆别名可能绕开约束。

1. Config::new 校验初值并从零计数。Running 是 watch 中的 Arc 快照。begin 在锁外克隆模型，Transaction 只编辑 Candidate，丢弃即取消。
2. commit 消耗事务，拒绝异中心，在发布锁外校验并检查版本耗尽，在 watch 写临界区比较基线 Arc 后整体替换。并发过期提交返回 Conflict。rollback 对同中心保留的旧快照重新校验，生成新版本。无内置历史库。
3. 配置订阅首次读取最新值，可合并中间版本。关闭后取完未读值再返回 None。配置快照与状态表的变化集合是两套机制。
4. save 在同一中心串行选取快照，检查 JSON 往返和校验结果，写同目录独占临时文件、同步文件、重命名并同步目录。目录同步失败时新文件已可见，断电持久性未确认。load 核对格式、版本、CRC 和模型，仅缺文件时可用显式默认值。每个路径约定一个保存中心，文件 I/O 同步执行。CRC 用于检测意外损坏。

## API 示例与验证

下面展示最小表访问和订阅初始化。完整异步处理和配置示例见[集成测试](../../crates/platform/tests/config_dataflow.rs)。[接口清单](../reports/RS-T7-code-inventory.md)按模块列出类型、方法与错误。

```rust
use nos_platform::data::{Table, TableSpec, share_table};
use std::num::NonZeroUsize;

struct Ports;
impl TableSpec for Ports {
    type Key = u32;
    type Entry = bool;
    const NAME: &'static str = "ports";
}

fn main() -> Result<(), nos_platform::data::Poisoned> {
    let (mut writer, reader) = share_table(Table::<Ports>::new());
    let mut sub = reader.subscribe(NonZeroUsize::MIN)?;
    writer.upsert(7, true)?;
    let mut view = Vec::new();
    let version = sub.resync(|k, v| view.push((*k, *v)))?;
    assert_eq!((version, view), (1, vec![(7, true)]));
    Ok(())
}
```

仓库根目录运行 `./scripts/verify.sh` 完成格式、检查、严格 Clippy、测试、Release 库及 rustdoc 构建。API 文档位于 `target/doc/nos_platform/index.html`，日志位于 `target/verification/`。Linux 双架构 CI 使用同一脚本。独立构建库使用 `cargo build --workspace --release --locked`。

[性能归档](../reports/RS-T6.3-performance.md) 中，百万项、16 槽、16 个轮转键、批长 256 的写吞吐达到原基线的 5.723 倍和 6.858 倍。短周期折叠只减少发布工作。槽数、键分布、消费速度和读锁竞争影响吞吐与尾延迟。两轮五分钟 ARM64 混合验证不能证明长期生产稳定性。详见[验收审核](../reports/RS-T7-architecture-review.md)。

---

## RS-T0 原始目标架构（历史规划）

以下内容为工程初始化时的目标与备选机制，保留用于决策追溯。当前能力以上文和对应设计为准。产品仅有入口骨架，协议、硬件、监管与跨节点能力均未交付。

### 定位与边界

目标是构建可按产品裁剪、可验证、可持续演进的 Rust NOS。吸收 Gemini-NOS 的网络需求和运维经验，使用 Rust 所有权、类型系统和成熟生态重新设计。单仓库维护 Cargo Workspace，优先支持 Linux ARM64、x86_64。

下图描述目标依赖方向，箭头表示使用或组装。RS-T0 只建立 Platform 库入口。其余能力按[路线](../development/roadmap.md)引入，具体机制的确定程度见[决策记录](architecture-decisions.md)。

```mermaid
flowchart TD
    P[Product 组装与部署] --> M[Management 管理接口]
    P --> N[Network 业务与协议]
    P --> H[HAL 硬件适配]
    P --> F[Platform 通用能力]
    M --> D[Model 配置与公共状态类型]
    M --> F
    N --> D
    N --> F
    H --> D
    F --> L[Linux 系统资源]
    H --> A[设备 SDK 与 ASIC]
```

- Product 选择业务集合、部署位置和具体适配器，创建运行时和平台资源，按构造参数注入强类型 Handle。启动时检查依赖完整性，按依赖顺序就绪，停止时先关闭入口再释放资源。
- Management 将 CLI、NETCONF、gNMI 请求转换成模型操作，分别展示期望值和实际值。Network 负责协议计算与网络策略，两者通过公开契约交互。
- Model 定义网络标识、键值、配置约束和共享状态语义，保持独立于具体协议实现和存储后端。Platform 只面向通用类型与机制，禁止反向依赖 Model、Network 或产品。
- HAL 适配真实硬件。建议由消费侧定义窄接口，Product 绑定实现，业务不持有厂商 SDK 对象。图中 HAL 对 Model 的依赖仅用于必要的公共语义转换。

### 运行与业务编程

默认每个控制面部署单元采用单进程、多线程、多任务。Product 创建 Tokio 运行时，异步任务等待 I/O、定时器或数据变化。业务对象持有显式依赖和私有状态，短操作直接调用类型化方法，需要排队或取消的请求使用有界通道。阻塞调用应隔离，密集计算按测量结果考虑 Rayon。禁止自研调度器、全局服务查找、动态组件加载和统一 Actor 框架。

建议按产品清单选配功能，仅在确有编译裁剪需求时使用 Cargo features。缺少必需能力应在启动期报告，未选择的业务不启动任务。关键任务退出由所属监管者判断是否能从权威数据重建，限制重试频率，无法安全恢复时隔离故障并告警。单进程共享故障域，进程级故障需由外部部署机制处理。

### 数据分类与驱动路径

```text
NOS Data
├── Configuration Data
└── State Data
    ├── Public State Data
    └── Private State Data
```

| 分类 | 权威来源 | 消费方式 |
|---|---|---|
| 配置 | 已提交的强类型意图 | 业务按版本应用，管理面跟踪结果 |
| 公共状态 | 表的指定生产者 | 授权读取共享数据，订阅增量 |
| 私有状态 | 业务对象 | 由业务直接维护 Rust struct、enum、HashMap、Vec 等 |

例如提交接口启用配置后，接口业务尝试应用，结合 Linux 或硬件反馈发布接口实际状态。路由业务据此重算受影响的下一跳，转发业务再协调 FIB。管理面可以看到配置已经提交且接口仍未就绪。BGP Peer FSM、OSPF LSDB 和计算中间值留在业务内部，仅将需要共享的结果投影到公共表。

#### 公共状态数据中心

统一强类型 Table Framework 约束键、值、访问语义与错误。接口、端口、路由、MAC、VLAN、邻居、下一跳、FIB 等表可独立选择存储，例如精确查询与前缀匹配有不同需求。表定义和网络规则属于 Model 与业务，Platform 不理解路由优选。

业务在建表时保留唯一写权限，读者只获得限定范围的读句柄。进程内优先借用或共享不可变引用，避免为每个读者复制整表。跨线程可考虑 Arc，需评估旧版本滞留。批量写入必须定义可见边界和失败语义，不能默认多表原子性。仅对有恢复或跨板需求的表设计复制策略。

#### 配置数据中心

Candidate 是待编辑配置，Running 是已提交意图，Startup 是启动恢复来源。RS-T27 以首次编辑每个键时读取的原值检测冲突，先做类型和域内校验，再执行跨域约束检查（如引用的网络实例是否存在）。并发冲突或校验失败应保留旧 Running。提交成功产生新版本并通知业务，实际应用进度和失败原因独立回报，允许按版本重试和对账。

持久化需要记录模式版本、配置版本及恢复点，明确掉电时的提交边界。只有显式 Save 将 Running 写入 Format 2 Startup，旧文件通过离线工具转换。不得将提交成功解释为硬件已生效。

#### 订阅与增量处理

建议消费者从带版本快照开始，衔接该版本之后的变化集合，按键处理增删改。需要验证订阅注册与快照之间没有遗漏窗口。批次应标识所属表、作用域和版本范围，消费者应能处理重复通知。慢消费者不得无限积压，队列溢出或版本断档时标记失步并重新同步。通知用于提示变化，权威表用于恢复。顺序保证、合并策略和重放窗口需实测。

### Platform 能力与接口边界

| 能力域 | 提供的通用机制 | 业务或产品负责 |
|---|---|---|
| Data Store | 类型化访问、所有权、批量操作 | 表模型、存储需求和写者 |
| Subscription | 变化集合、版本衔接与失步信号 | 增量计算和重建 |
| Configuration | 事务、校验入口、版本持久化 | 域规则与实际应用 |
| Supervision | 任务退出检测、恢复控制 | 关键性和安全重启条件 |
| System Access | Linux 系统调用与事件封装 | 网络策略 |
| Observability | 日志、统计、诊断上下文 | 指标语义与告警条件 |
| Resource | 资源配额、分配及归还 | 资源用途与预算 |
| Distribution | 跨节点同步、断线重连 | 数据范围与权威节点 |
| Reliability | 检查点、恢复与切换协调 | 业务连续性和对账规则 |

M1 聚焦前三项，其余仅规划。接口应显式表达生命周期、错误、并发和访问能力，隐藏内部锁与存储布局。

### 网络实例、虚拟设备与报文

虚拟设备是产品组合与管理隔离单元，网络实例是路由等数据的作用域。建议一个虚拟设备可拥有多个实例，使用独立标识类型，并在句柄授权、键空间、订阅过滤和资源回收时保持一致。是否映射到 Linux namespace 或 VRF 由产品需求和隔离验证决定。

Platform 负责 Linux socket、接口事件和内核交互，HAL 负责芯片端口、硬件表项和报文收发适配。控制协议优先复用 Linux 协议栈。建议接收侧携带入口端口和实例信息，校验长度、限速后分发给业务，发送侧经明确出口交还适配器。报文缓冲共享须定义释放时机和过载丢弃统计。常规数据转发由独立转发面承担，T0 不建设用户态协议栈。

### 分布式、HA 与 ISSU

单进程优先适用于节点内部。跨板部署时按资源和表划分权威节点，明确远端副本新鲜度。建议通过版本化快照加增量同步，重连时校验代次，旧写者必须失去写权后新写者才能接管。分区时的可写范围、冲突处理与带宽成本有待验证。

控制面和转发面独立管理生命周期。HA、ISSU 的目标是业务不中断。建议升级前检查版本兼容和恢复点，保留可用转发状态，切换控制权后重建业务并比对实际表项，失败时按兼容窗口回退。单机重启、双机切换及滚动升级需分别测量丢包、会话保持和恢复时间。硬件能否保表需要逐产品验证，不承诺零丢包，也不要求组件级热替换。

### 分阶段交付

M0 建立工程与约束，M1 验证数据核心，M2 打通最小配置到转发的闭环，M3 验证故障恢复，M4 扩展跨节点同步，M5 扩展网络业务。每阶段以可复现测试和架构复核决定下一步。

### RS-T25 配置通知

配置实例在事务写锁内按统一版本登记有效变化，解锁后唤醒业务持有的表订阅。业务自主消费变化或同步当前状态，跨表读取仍使用 `with_running`。详见[设计与锁边界](../reports/RS-T25-design.md)和[订阅指南](../user-guide/data-core.md#rs-t25-配置变化订阅)。

## 配置表

[Config Center 事务、历史和 Startup](config/config-center.md) · [使用指南](../user-guide/config-center.md)

### RS-T27 产品配置路径

Product 指定历史预算、启动文件和 Runtime。Management 的 Configuration 组装强类型句柄，Interface 和 Route 各自注册配置表、存储和校验。目录冻结并恢复成功后才启动业务，随后开放 UDS。CLI 在一个 Candidate 内同时编辑两张表。实例提交时登记变化，业务分别读取本表的新值或删除标记。接口发布实际状态，Route 结合接口状态与静态意图维护 RIB，Forwarding 协调 FIB 与 Linux。运行态表继续使用 Data Core，跨表配置原子性只覆盖配置事务。见 [RS-T27 设计](../reports/RS-T27-design.md)。

## RS-T28 路由表与确认转发表

Route 调用 create_rib 选择 PatriciaTrie<Prefix, Entry>。Forwarding 调用 create_fib 选择独立的 PatriciaTrie<Prefix, Confirmed>。两个入口分别由本业务的 prepare 调用，创建时取得有序和前缀读能力，唯一写句柄留在 Manager 内。两表均通过 Data Core 原有批次、版本、订阅及重同步机制更新。Route 按接口实际状态与配置意图选路，Forwarding 使用静态写 ACK 与直连实际观察确认路径。内核独立执行逐包转发。

Query 原有 get 和 all 保留。reader().prefixes() 提供最长覆盖、父级、祖先和后代。reader().ordered() 提供范围、定位、后继与实时弱一致分页。T28 原有完整显示复制有序结果，T33 对 CLI 的变更见上文。详见[装配图与访问路径](../reports/RS-T28-rib-fib-migration.md)及[查询契约](../reports/RS-T28-prefix-query-report.md)。


## RS-T29 Route 增量计算

Route 在 Manager 内维护配置候选、网关到目的的反向依赖及接口拓扑。普通配置变化仅调整变化键，按目的前缀去重，重新比较同一目的的完整候选集合。接口变化通过新旧直连范围和本地地址差集定位受影响网关。未选中与不可达的配置也参与依赖维护。只有实际优选结果变化时才调用原唯一写者的 apply_batch。

首次 Ready、订阅溢出和有效性恢复保留全量路径。配置订阅、Interface 实例替换、RIB 与 FIB 版本及独立存储职责不变。RS-T29 当时的 Forwarding 全量协调已由 RS-T30-R2 替代。详见[事件与恢复设计](../reports/RS-T29-incremental-design.md)。

### RS-T30-R2 静态路由增量下发

按 [RS-ADJ-33～36](../reports/RS-T30-R2-implementation-report.md)，Config → Route → RIB → Forwarding → Linux → FIB 复用唯一写者及原有订阅。按变更键比较 RIB 和 FIB，释放读锁后串行发送排他 Add、直接 Replace 或精确 Delete。正常静态写不查询内核。只发布成功 ACK 对应的真实变化。

NOS 独占命名空间内 IPv4 main、TOS 0、目的前缀及长度、metric 4242 的普通单播位置。protocol 242 仅作标识。禁止外部抢占、替换、删除和冒用。不同 metric 可共存，实际选路仍由 Linux 决定。普通多播回声无需再协调。RIB 溢出重比两表，内核状态失信才执行异常恢复。冷启动不接管未确认残留。直连按需观察，local 不下发。[历史反例](../reports/RS-T30-R1-netlink-operation-report.md)继续约束部署。

### RS-T31 接口同步（带已知限制关闭）

Interface 仍是 Interface 表的唯一写者。interface.config 的键为接口名，地址属于 Settings。正常提交只对订阅变化键读取并协调。内核观察按 ifindex 定位，按名发布实际 State。删除地址前以严格过滤的 RTM_GETADDR 查询该接口，保护同网段从地址。静态路由的 ACK 裁决不适用于接口物理状态。操作回执用于判断写入结果和地址所有权，运行态取自 Link 和 IPv4 地址事件。初始发现、失步恢复保留全量读取。报告、表和下游订阅分别可见，不能当作跨表事务。

[RS-T31 反例](../reports/RS-T31-known-limitations.md)显示，同网段唯一主地址更换可能令 Linux 清空网关路由，而未变化的下一跳没有引起 FIB 更新。此时各组件 Ready 不能证明转发已收敛。正式裁决保留 V32 FAIL，不改变 RS-T29、RS-T30 的实现与职责。

## M3 性能和容量（RS-T35 已审定）

审定产品基线为 `73e5bf5`。固定 nos-router 默认 CurrentThread。Management 业务域选配不生成新的 Router SKU。静态路由配置最多 16384 条，接口配置最多 1024 个，产品同时接入最多 16 个管理会话，默认配置历史 128 条记录及 10000 个键。RIB/FIB 实时分页默认 256 行，无跨页快照。内存算法的百万条实验不改变产品上限。

ARM64 Neoverse-N1 双核普通 Release，默认空配置进程 RSS/PSS 为 4612/3038 KiB，空载为单核的 0.0224%。默认万条及 16384 条静态路由 RSS 中位数分别为 13684 和 18568 KiB。未包含系统、内核路由对象或其他进程。双 Worker 万条批增从发出提交到 FIB 可见约 170.5 ms，万条共享下一跳 Admin Up 约 179.5 ms。四路全读期间新增可见 P99 约 8.10 ms，独立持续写约 0.40 ms。四 Worker 属超额线程配置。

容量规划需要分别核算编辑、提交、依赖重算、逐条 Netlink 应答和管理查询。初始 Ready、FIB 报告、内核选路、端到端可达性分别验证。T31 V32 保留 FAIL，T34 V33 版本归因未验证。以上为共享测试机样本，不是服务承诺。详见 [M3 基线](../reports/RS-T35-summary.md)、[验收矩阵](../reports/RS-T35-verification.md)与[限制](../reports/RS-T35-known-limitations.md)。
