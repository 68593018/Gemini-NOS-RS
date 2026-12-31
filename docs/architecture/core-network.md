# Gemini-NOS-RS 核心网络业务设计说明书 · M3

## Interface

[模型](../../crates/model/network/interface/src/lib.rs) 按名称配置可选 Admin、MTU 和 IPv4 地址列表，内核 index 是观测值。运行表每接口一行，包含 Oper、链路属性和地址。[Manager::process](../../crates/network/interface/src/lib.rs) 合并配置订阅键，重同步时取新旧键并集。[discover、drain、observe、apply、confirm](../../crates/network/interface/src/reconcile.rs) 先订阅后发现，串行设置链路和增删地址，穿插排空事件。ACK 不能替代状态观测。LinkUpsert 沿用同索引地址，删除或重命名撤销旧关联，地址事件按集合去重。保留地址归属和从地址顺序，只删除有证据的地址。按脏名与活表比较后 publish，更新 applications。Ready、Applied、Oper 分别描述观察可用、配置满足与实际链路。

外部偏离可报 Failed，缺失端口重试，重建后按新索引应用。队列丢失、未知索引或解析错误使状态 Lost，清表隔离旧归属，重开重新发现。静默变化没有周期全扫兜底。[T31](../reports/RS-T31-incremental-design.md) 的 V32 仍可造成网关路由消失而 FIB 未撤销。

## Route

[配置键](../../crates/model/router/route/src/lib.rs) 为目的前缀和网关，值为单元。不同网关形成候选。[Topology](../../crates/router/route/src/select.rs) 收集所有本机地址，Admin Up 且 Oper Up 或 Unknown 的地址形成直连。先填直连，按有序候选取第一个可解析静态，其余保留未选或不可达原因。resolve 排除本地地址，扫描最长直连覆盖，拒绝广播、非法网络地址和歧义出口。无邻居探活、递归、ECMP、独立 Local 来源或动态协议。Linux local 表由系统处理。

[impact.rs](../../crates/router/route/src/impact.rs) 维护网关到目的反向关系。配置影响对应目的，接口变更虽按键读，仍重建并比较拓扑，按变化网段范围和本地地址差找网关。共享网关可触及所有目的。[Manager::drive](../../crates/router/route/src/lib.rs) 在首次同步、失步或换源时走重建，输入失效时 withdraw，普通 publish_delta 只写选中路径差异。Query::statics 获取候选视图，展示可全量复制。Query::get 和 reader().page 分别点查和分页。

## Forwarding

[drive → chunk → operation → send → publish](../../crates/router/forwarding/src/lib.rs) 订阅 RIB 和状态，等待 Ready 与版本匹配，合并键，每组最多 64 键。取两表自有值后释放锁。同静态路径无写，静态新增排他创建、删除精确旧路径、修改一次 REPLACE 无 CREATE。[kernel.rs](../../crates/router/forwarding/src/kernel.rs) 对直连另查活动设备及唯一匹配 main 路径。静态正常更新不 dump 内核全表。FIB 是 NOS 已确认的路径集合，不能表示全部 Linux 路由或保证流量可达。Query::get、FibReader::page 与 RIB 独立。

[Linux 操作](../../crates/platform/src/linux/route.rs) 按请求序号确认。独占同 netns IPv4 main 254、规范前缀及长度、TOS 0、metric 4242 普通单播位置。protocol 242 仅标识，不得据此接管。不同 metric 可共存，违规等值重建仍可能被误删。EEXIST 报 Conflict，明确拒绝保留原确认并登记失败或撤回失败，重试按最新目标执行。未知结果或旧路径缺失需重新观察。[故障及所有权原证据](../reports/RS-T30-R2-implementation-report.md)。

## 时序

以下取其他条件稳定、单一静态获选且无替代路径的分支。配置入口为 [Handler::execute](../../crates/router/route/src/cli.rs) 和 [管理事务](../../crates/syscomp/management/src/cli/config.rs)。F 代表 Forwarding，K 代表 Linux，R 代表 Route。

### 静态新增

```mermaid
sequenceDiagram
 CLI->>Config: ip route 后 commit
 Config-->>R: Intent.refresh 取变更键
 R->>RIB: publish_delta Upsert
 RIB-->>F: Changes 后检查 Route 状态
 F->>FIB: 查询原确认
 F->>K: add_route CREATE EXCL
 K-->>F: ACK 成功
 F->>FIB: apply_batch 新增
```

### 静态删除

```mermaid
sequenceDiagram
 CLI->>Config: no ip route 后 commit
 Config-->>R: Intent.refresh 取变更键
 R->>RIB: publish_delta Remove
 RIB-->>F: Changes 后检查 Route 状态
 F->>FIB: 查询原确认
 F->>K: delete_gateway_path
 K-->>F: ACK 成功
 F->>FIB: apply_batch 撤销
```

### 修改下一跳

```mermaid
sequenceDiagram
 CLI->>Config: 同事务删旧加新 后 commit
 Config-->>R: Intent.refresh 取变更键
 R->>RIB: publish_delta Upsert
 RIB-->>F: Changes 后检查 Route 状态
 F->>FIB: 查询原确认
 F->>K: replace_gateway_path
 K-->>F: ACK 成功
 F->>FIB: apply_batch 替换
```

### 接口 Down 引发撤销

```mermaid
sequenceDiagram
 K-->>Interface: LinkUpsert
 Interface->>State: observe 后 publish
 State-->>R: Interfaces.refresh
 R->>R: topology_change 找覆盖网关与目的
 R->>RIB: Remove 直连与受影响静态
 RIB-->>F: 变化键
 F->>K: 核实直连并对静态执行 Delete
 K-->>F: 观察结果及成功 ACK
 F->>FIB: 发布确认差异
```

直连观察与静态写按键处理。若旧路径已消失，转入下述异常分支。

### 接口恢复重新安装

```mermaid
sequenceDiagram
 K-->>Interface: LinkUpsert
 Interface->>State: observe 后 publish
 State-->>R: Interfaces.refresh
 R->>R: topology_change 找覆盖网关与目的
 R->>RIB: Upsert 直连与受影响静态
 RIB-->>F: 变化键
 F->>K: 核实直连并对静态执行 Add
 K-->>F: 观察结果及成功 ACK
 F->>FIB: 发布确认差异
```

直连观察与静态写按键处理。若旧路径已消失，转入下述异常分支。

### RIB 溢出

```mermaid
sequenceDiagram
 RIB-->>F: ResyncRequired
 F->>RIB: sub.resync 收集当前键与版本
 F->>FIB: full 合并原键、重试和应用键
 F->>F: Ready 时 chunk 重比最新值
 F->>K: 仅必要写入
 K-->>F: ACK
 F->>FIB: publish
```

### Netlink 失步

```mermaid
sequenceDiagram
 K-->>F: ENOBUFS 或 ACK 结果未知
 F->>F: invalidate 暂存可核对路径
 F->>FIB: 清除失信状态
 F->>K: 重开连接及事件订阅并读 Snapshot
 K-->>F: 链路与路由
 F->>F: verify 身份、属性及唯一性
 F->>FIB: 恢复可确认项
 F->>RIB: 重新订阅并按当前目标调和
```

### 产品冷启动

```mermaid
sequenceDiagram
 main->>Product: Runtime.block_on
 Product->>Config: Configuration.product 注册、读 Startup 并校验
 Config-->>Product: Running 及表能力
 Product->>Interface: prepare 配置订阅与状态表
 Product->>R: prepare 配置和接口输入、RIB
 Product->>F: prepare RIB 输入、FIB
 Product->>Management: Queries 及 UDS bind
 Product->>Product: 环境检查后顺序 spawn 四任务
 Interface-->>R: 初次发现与发布
 R-->>F: 全量选路和 Ready
 F->>K: 调和
 K-->>F: ACK 或观察
 F->>FIB: 确认发布
```

[产品入口](../../products/router/src/product.rs) 在恢复失败时中止，不能把监听成功解释为 FIB 就绪。
