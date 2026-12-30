# RS-T22 后续必须继承的限制

| 编号 | 边界和处理 |
|---|---|
| L1–L2 | 公共借用查询与 Resync 有动态回调。保留静态 ReadHandle，热点先按业务数据测量。Resync 的一次读锁覆盖全表。 |
| L3–L4 | 页大小和 Key 克隆均会影响写端。见[对照](RS-T22-optimization-report.md)。RS-T34 在实际 CLI 下复核，当前无全局页大小配置。 |
| L5 | 写锁内契约错误可中毒。禁止清毒继续使用。异常恢复策略须独立裁决。 |
| L6–L8 | RS-T21 的约 183.11 MiB、192 B/项是历史合成样本。逐位比较、精确查找、Walk 和 Ancestors 临时分配保留。等 RIB/FIB 接入后按实际 Entry、地址分布和内存再决策。 |
| L9 | RS-T28 强制验证业务 Prefix 构造和解码、地址族、Host Bits、Eq / Hash / Ord / PrefixKey 及有界分页。 |
| L10 | HashMap 加有序索引无当前业务依据，按实际需求安排。 |
| L11 | 多读者与锁调度对机器负载敏感。双核结果不能推导更多物理核的扩展率或生产 SLA。 |

当前不变更 RIB、FIB、Interface、Forwarding、Product、Config Center 或 CLI，不启动新存储算法、调度框架或 RS-T23。
