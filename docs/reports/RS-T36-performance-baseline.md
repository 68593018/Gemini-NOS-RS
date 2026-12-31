# Gemini-NOS-RS M3 综合性能基线报告

冻结 [T35](RS-T35-summary.md) 归档 4144e1c8c80417d9f020f23d11f9a0985faf8c2b，测量工具 2ecd798，普通 B 生产树 73e5bf5664a14a662c04101f74c57974531bbd03。ARM64 Neoverse-N1 双核、12210628 KiB、Ubuntu 26.04.1 Linux 7.0.0-1017-oracle，rustc 1.101.0、Cargo 默认 Release --locked。一次预热五轮，时间默认 P50，吞吐按轮，文件长度直接计数，n=5 高分位即最大。进程冷启动不清系统缓存。沿用[每项样本数与分位](evidence/RS-T35/metrics.csv)、[原始日志及环境](evidence/RS-T35/raw.tar.gz)、[校验](evidence/RS-T35/SHA256SUMS)，本期未重测。

|场景及口径|基线|Runtime 和原始分组|
|---|---|---|
|nos-router 文件|4,946,648 B|[Release B](RS-T35-resource-report.md)|
|固定全功能空配置服务进程|RSS 4,612 KiB，PSS 3,038 KiB|[current idle-B-0](RS-T35-resource-report.md)|
|静置 1 秒线程 schedstat 之和|单核 0.0224%|current 同组|
|10K / 16,384 静态 RSS|13,684 / 18,568 KiB|[current idle-B](RS-T35-resource-report.md)|
|百万 /32 精确 / LPM / 无竞争离散更新|1.40 / 1.36 / 1.56 µs|[同步公开句柄，每类每轮 20,000 次，步长 7919，写含构造](RS-T35-datacore-performance.md)|
|10K 单增 / 删 / 同事务换网关|0.337 / 0.244 / 0.320 ms|[MultiThread 2，netns，发 commit 到 FIB](RS-T35-routing-performance.md)|
|万条批增 / 删 / 改|170.5 / 149.9 / 180.6 ms|同上，排除逐行编辑和独立内核复核|
|万条共享下一跳 Admin Down / Up|21.76 / 179.53 ms|[MultiThread 2，至 FIB](RS-T35-routing-performance.md)|
|4 / 16 会话混合全读|114 / 103 req/s|[MultiThread 2，10K 加两直连，RIB/FIB 各半](RS-T35-concurrency-performance.md)|
|四会话混合全读双 Worker 相对 current|+27.6%|同组 114.04 对 89.382 req/s，点查反降 22.3%|

最小值不含 Linux、客户端或整机服务。百万仅内存算法。插桩版万条新增累计发送到 ACK 折合约 9.26 万次/s，不能用作端到端速率。静态配置不代表 BGP 学习。双核上 4 Worker 属超配，x86_64 只有功能 CI。优先关注串行下发、全读竞争写尾和共享依赖，详见[开放清单](RS-T36-known-limitations.md)。不据此承诺 SLA。
