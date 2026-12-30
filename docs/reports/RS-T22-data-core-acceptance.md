# Data Core 多 Storage 专项验收

**CONDITIONAL READY，建议正式架构审核通过后关闭专项。** 交付以最终提交的双架构 CI 成功为前提。当前分支不合入 main，不启动 RS-T23。验收范围限于进程内共享表和合成数据，不承诺生产 SLA。

## 能力和接口

| 实现 | Basic | Ordered | Prefix | 适用 |
|---|---|---|---|---|
| HashMap | 是 | 否 | 否 | 默认、精确查询 |
| BTreeMap | 是 | 是 | 否 | 配置、有序区间、分页 |
| Patricia Trie | 是 | 是 | 是 | 单地址族前缀、LPM、祖先与子前缀 |

[最终公共接口清单](../architecture/data/RS-T22-data-core.md)按方法列出 TableSpec、Storage、OrderedStorage、PrefixStorage、PrefixKey、Table、share_table、ReadHandle、WriteHandle、Mutation、Outcome、Reader、OrderedReader、PrefixReader、Page、Bounds、Subscription、PublicSubscription、SubscriptionUpdate、Tables、Prepared、Request、Capability 和错误类型。业务所有者选择并声明能力，目录冻结后复用强类型视图。[使用指南](../user-guide/data-core.md)覆盖回调、隔离和异常处理。

基线 data 目录 7 个 Rust 文件共 2254 物理行，含注释、测试与条件计数器。最终 2258 行。shared.rs 仅追加 4 行 cfg(test) 入口，**生产路径变更 0 行**。平台直接依赖为内部 nos-contract 和 serde、serde_json、tokio，Linux 可选 rtnetlink。数据共享层使用标准库集合与 RwLock、Tokio Notify。Cargo 与业务路径无变化。见 [base.log](evidence/RS-T22/base.log) 和 [audit.log](evidence/RS-T22/audit.log)。

## 百万项结果

ARM64 双核，Release 三轮中位数。原生矩阵使用合成 Net 与 u64，排除输入键数组。内存为进程增量。

| 后端 | 建表 ms | 精确 ns | RSS MiB | PSS MiB | PSS B/项 |
|---|---:|---:|---:|---:|---:|
| HashMap | 321.73 | 234.48 | 98.84 | 98.77 | 103.57 |
| BTreeMap | 494.05 | 368.55 | 63.74 | 63.68 | 66.77 |
| IPv4 Trie | 1242.18 | 1166.46 | 183.17 | 183.11 | 192.01 |
| IPv6 Trie | 1314.70 | 1390.01 | 183.17 | 183.11 | 192.00 |

另用 u64 键、16 B Entry 的 HashMap 绑定单核换序复测，每路径 12 个正式样本。百万项泛型 / 公共借用 / 公共复制为 207.31 / 212.35 / 214.32 ns。泛型 / 公共同步为 5.47 / 6.45 ns 每行。保留动态分派和原子同步。仅复制末键的候选改善 BTreeMap，但 Trie 四档中页均回退，放弃。详见[独立对照](RS-T22-optimization-report.md)。

1 写 4 读主测的 64 / 1024 项写等 P99 分别为 BTreeMap 0.88 / 355.80 μs、Trie 2.36 / 60.84 μs。主测与稳定性进程重叠，退出后复测为 0.12 / 0.08 和 0.08 / 45.56 μs。连续同步下单次等待曾达 230.99 ms。所有写端均完成，没有可承诺的等待上界。建议 64 项起测，回调避免长时工作。详见[完整性能与复测](RS-T22-performance-report.md)。

## 一致性和退出

四种构建组合各通过 134 项，逐名保留历史 130 项。三路由器两主机、Startup、五种 Runtime、独立构建与裁剪见[工程回归](RS-T22-regression-report.md)。非法键在写锁内断言可中毒。批量中断可能已经修改数据并推进版本，未发布变化。订阅可感知错误，未受影响表继续工作。读回调异常不毒化读锁。锁外写端退出由 JoinError 与 Closed 区分。见[故障边界](RS-T22-reliability-report.md)。

[稳定性](RS-T22-stability-report.md)两轮各 1800 秒。CurrentThread 成功变更 1,573,095,512 次，MultiThread 1,602,834,024 次。四表最终版本与确认一致，退出活跃 Task 均为 0。未观察到正常路径数据错误或持续泄漏。

## 关闭条件

[验收矩阵](RS-T22-verification.md)和最终回执共同覆盖 V1 至 V50。保留[限制 L1 至 L11](RS-T22-known-limitations.md)。RS-T28 在实际 Prefix Model 强制验证合法性和排序，RS-T34 再落实 CLI 分页。真实 RIB/FIB 接入后再评估内存和精确查找成本。现有证据支持进入关闭审核，未授权合并。
