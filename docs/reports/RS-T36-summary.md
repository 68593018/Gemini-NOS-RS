# Gemini-NOS-RS M3 版本发布说明与 RS-T36 验收建议

**CONDITIONAL READY**。建议正式审核接受下列边界后将 M3 记为 **CLOSED WITH KNOWN LIMITATIONS**。本文件是送审基线，尚未批准 M3 关闭或发布。T35 已按[审核](RS-T35-architecture-review.md)关闭。T36 仅更新文档、验证触发和证据。未改变产品、依赖、默认值或配置格式。继续配套部署 CLI 和服务端。禁止外部争用 NOS 路由位置。更换唯一同网段主地址可能中断转发，须独立核查内核和流量。

## 十五项答复

1. [追溯](RS-T36-task-traceability.md)显示 M0 建立工程和验证，M1 建成强类型表、订阅和配置基础，M2 打通 Linux IPv4 配置至转发、CLI 和多线程，M3 分拆业务、引入多后端和配置表、增量同步、声明式命令、分页、业务自主准备并量化边界。
2. [裁决](RS-T36-architecture-audit.md)未全部落成。ADJ-22 的下一跳仍扫描直连，23 未独立建模 Local，24 缺复合索引，27 的真实撤回拒绝仍缺证。缺正式原文的编号不判通过。
3. 未见重大依赖倒置或循环。主要边界风险是 Linux 独占依赖部署纪律，确认状态可能偏离真实内核。
4. Data Core 足以支持现规模新业务。读锁范围、批次失败、溢出与回调成本仍须按场景验收。
5. Interface 从配置发布状态，Route 消费配置和接口表写 RIB，Forwarding 订阅 RIB 并按确认结果写 FIB，实际回放通过。
6. [T15.1](RS-T15.1-performance-report.md) 追踪到双核同时执行。四 Worker 未证明四核扩展。
7. Product 保留依赖连接、启动版本和行数观察、监督与清理。没有接管选路、表写入或命令语义。固定组合需要显式改线。
8. ARM64 空配置默认服务进程 RSS 4612 KiB、PSS 3038 KiB，空载 0.0224% 单核。
9. [能力清单](RS-T36-product-capability.md)限定 1024 接口配置、16384 静态和 16 会话。[性能基线](RS-T36-performance-baseline.md)给出单条、批量、共享网关和并行样本，百万仅内存。
10. 批量逐行配置与串行 ACK、完整查询竞争、共享依赖扇出是当前主要瓶颈。
11. [未关闭事项](RS-T36-known-limitations.md)中最高优先级正确性风险为 T31 V32 FAIL。T34 V33、T35 V26 等未验证结论不变。
12. 未来接口及协议改动须回归 V32、地址归属、同位置竞争、外删与拒删、ENOBUFS、溢出、强杀残留、配置恢复和混合读写。
13. [M4 条件](RS-T36-m4-readiness.md)具备，需先审新对象身份、Local、协议候选及撤路语义。
14. 暂无全面预建 Platform 的必要。先按真实业务给出资源与收敛预算。
15. [回归报告](RS-T36-regression-report.md)和[验收矩阵](RS-T36-verification.md)支持有条件关闭建议。请审核历史限制、裁决差距及证据缺口。未合入 T36、未打标签、未启动下一任务。

## 交付导航

[总体架构](../architecture/software-architecture.md) · [Data Core](../architecture/data/RS-T22-data-core.md) · [核心业务](../architecture/core-network.md) · [配置及管理](../architecture/config/config-center.md) · [业务开发](../development/development-guide.md) · [构建运行](../user-guide/router.md) · [版本与校验](RS-T36-version.md)
