# RS-T28 RIB 与 FIB 迁移

## 审核基线 aa357ea

```text
Product ── share_table(Table::<RibTable>::new()) ── HashMap<Prefix,Entry>
  │           Route 持有 Writer，Forwarding 和 Route Query 持有 ReadHandle
  └────── share_table(Table::<FibTable>::new()) ── HashMap<Prefix,Confirmed>
              Forwarding 持有 Writer，Forwarding Query 持有 ReadHandle
```

两张表均由 products/router/src/product.rs 构造。RibTable 定义在 crates/model/router/route，FibTable 定义在 crates/model/router/forwarding。Prefix 的网络地址和长度为私有字段，构造与 serde 解码共用 new，原来没有 PrefixKey。Entry 包含目的前缀、来源、下一跳网关、接口名与索引。Confirmed 额外携带内核表、协议及 metric。

Route 从 Interface 订阅和配置订阅生成计算输入，select::calculate 全量选路。publish 用现有 published 与本轮结果比较，将差异交给 apply_batch。Forwarding 通过 watch 传入的 RIB 读句柄订阅变化，对照 Route 状态和版本，Resync 到临时 BTreeMap 后进行全量内核核对。先移除无法确认的存量，再按所有权决定增删，操作后重新读取 Snapshot 并 confirm，最后发布 FIB。已有工作集和临时映射不提供查询入口，均保留原用途。

两个 Query 的 get 都通过 with_entry 克隆单条。all 通过 with_all 克隆全表，解锁后按 destination 排序。Management 的 cli/route.rs 与 cli/forwarding.rs 用 get 或 all 再格式化。路由候选、应用状态及失败列表继续使用业务已有的有序映射。未发现依赖 HashMap 遍历顺序的生产逻辑。测试中 route-check 的快慢订阅、route-scale、forwarding-check、management-check 和生命周期用例直接依赖默认后端，需随创建入口调整。见 before.txt。

## Data Core 审计

RS-T21 8202a49 的 PatriciaTrie 在独立节点中保存代表键、深度、可选值和两个子节点，按位压缩分支。RS-T22 4887f818 至本次基线的 crates/contract、crates/platform/src/data 无差异。OrderedStorage 的 range 通过 walk 从下界定位，PrefixStorage 的 covering 用于最长匹配和父级定位。普通 Storage::iter 契约没有顺序保证。公共 OrderedReader 与 PrefixReader 由 Tables::create_ordered_prefix 注册到同一实例，ReadHandle 的内部读锁入口及公共 Reader 构造函数均非业务可见。参见 [T21 限制](RS-T21-known-limitations.md) 和 [T22 限制](RS-T22-known-limitations.md)。

## 迁移后

```text
Interface Table + Static Route Config
             │
       Route 既有选路 ──唯一 Writer──▶ RIB Patricia A ──▶ Route Query
                                       │
                               订阅、版本、Resync
                                       ▼
Linux main ◀── Netlink 增删及回读 ── Forwarding
                                       │
                               唯一 Writer，已确认路径
                                       ▼
                                  FIB Patricia B ──▶ Forwarding Query
```

Route 的 create_rib 和 Forwarding 的 create_fib 各自在本业务 lib.rs 内创建一次本地 Tables，调用 create_ordered_prefix 注册一张表。两个 require 请求在 prepare 后解析为指向同一张表的 OrderedReader 和 PrefixReader，随后丢弃临时目录。每次调用新建一棵树。Product 调用两个入口并显式传递句柄，没有进程级目录、额外索引或后台任务。两个 Writer 类型都是现有 WriteHandle 的别名，Product 将所有权移交给对应 Manager。读侧通过两个不可拆换的私有字段保持能力指向同一实例。

|位置|原路径|迁移后|
|---|---|---|
|Product|为 RIB 和 FIB 直接创建默认表|调用业务创建入口，仍直接创建接口表|
|Route|ReadHandle、默认 WriteHandle|RibReader、RibWriter，批量发布与变更算法不变|
|Forwarding 输入|RIB ReadHandle 订阅与全量读|同一 RibReader 的 ordered().subscribe，公共订阅复用底层游标|
|Forwarding 输出|HashMap 确认表|FibReader、FibWriter，内核读取与确认后写入独立表|
|全表显示|复制后在锁外排序|OrderedReader::range 按键升序逐行克隆，锁外格式化|
|CLI|精确或完整查询|命令、响应、失败提示和 UDS 帧不变|

入口类型从静态 ReadHandle 变为基于同一 Data Core 句柄的公共读能力。原因是共享读锁和 Reader 构造器均为 Platform 内部接口。仅在两个业务的创建处使用局部目录，可以在不放开内部读锁的前提下取得有序和前缀视图。没有更改公共架构。原 Query::get、all、report 等调用兼容，直接装配 Manager 的夹具需改用新的创建入口。

## 代码范围

aa357ea 至 3c27fc5，按 git diff --numstat 统计四个生产文件共增加 144 行、删除 32 行。Route Model 增 20，Route 增 58 删 11，Forwarding 增 60 删 13，Product 增 6 删 8。单列的 lifecycle.rs 和 tools 下夹具只在测试构建中使用。Data Core、Contract、Config Center、Interface、Management、select.rs、kernel.rs、Cargo.lock 均无变更。Patricia 只在用户态维护控制面数据，内核按原路由表转发。
