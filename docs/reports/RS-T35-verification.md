# RS-T35 验收矩阵

本表状态评价本次证据覆盖和可复核性。V 编号仅指 T35。历史问题沿用原状态，尤其是 [T31 V32 FAIL](RS-T31-architecture-review.md)。[原始证据包](evidence/RS-T35/raw.tar.gz)内路径均相对 raw/，其余文件见[证据目录](evidence/RS-T35)。[复验步骤](../../tools/t35/README.md)与[分位 CSV](evidence/RS-T35/metrics.csv)给出统计口径及全部正式样本数。

|编号|验收条件|测试方法|实际结果|原始证据|状态|
|---|---|---|---|---|---|
|V1|核对 T34 正式授权与最终版本|检查 head_sha 和两原生作业|73e5bf5，52924453068 双绿|t34.json、[审核](RS-T34-architecture-review.md)|PASS|
|V2|快进且不改审核树|比较引用与合入后 Verify|e97b8b8 → 73e5bf5，52939147149 双绿|environment、main.json|PASS|
|V3|关闭时保留风险和选配边界|对照 T34 及上游清单|带限制关闭，V33 未验证，固定产品，不启动 R1|[限制](RS-T35-known-limitations.md)、features|PASS|
|V4|从最新 main 分支并隔离改动|比较提交祖先和生产路径|基线 73e5bf5，生产路径无改动|environment、scope|PASS|
|V5|S1/S2 启停和空载|进程日志与 procfs|默认空载 RSS 4612 KiB，14 FD，监听时 4 Task|linux/idle-B-{0,1}|PASS|
|V6|S3～S5 达到产品边界|恢复并枚举每条目的与网关|1K、10K、16384 核对，未提升上限|linux/idle-B-*、linux/route-B-*|PASS|
|V7|S6/S7 接口资源|dummy 配置保存、恢复、统计 Applied|100 和 1000 均应用|linux/ports-B-*|PASS|
|V8|S8～S10 业务峰值与趋势|独立采样、累计高水位和启停计数|查询、持续更新及混合均有记录，Task 仅启动及退出|peaks、soak-*|PASS|
|V9|四规模基本操作|T28 行模型上逐次计时|散列、Trie、增删改、批写分布齐备|memory/core-*|PASS|
|V10|最长匹配、分页、长读阻塞|T28 index 与首中尾各 256 行|四规模均校验行数及写等待|memory/index-*、memory/core-*|PASS|
|V11|通知、合并与溢出|容量 8，单键连续 16 写与 9 键溢出|返回一个不同键，溢出后重扫行数正确|memory/core-*、core.rs|PASS|
|V12|复测四读写尾|P5-read 批长 64 与 0/1/4 读者单写|保留直方图和高分位，未重判 T8 版本差|memory/p5-*、memory/hist-*|PASS|
|V13|单增删改及重复|三规模 UDS 与内核点查|重复命令拒绝，等价事务另测|linux/route-B-*|PASS|
|V14|区分处理阶段|独立诊断与原版分开|提交、刷新、发布、通知和发送应答可分，重扫无增量感知点|linux/route-T-*|PASS|
|V15|四档批量增删改|逐行编辑，一次提交，核对全表|10、100、1000、10000，含同事务换下一跳|linux/route-B-10000|PASS|
|V16|识别下发成本|累计 send 和表发布次数|明确发送含 ACK 等待，共享重扫另计|linux/route-T-10000|PASS|
|V17|真实接口和下一跳收敛|Admin、对端 carrier、地址、主备、重建、无关 MTU|100/1K/10K 收敛，备选和重建功能通过，V32 另保留|linux/route-B-*、extra/association|PASS|
|V18|内存大规模依赖|原 T29 Manager、候选复制和断联恢复|10K、100K、1M 校验变化数、恢复行数及退出|memory/route-*|PASS|
|V19|五种 Runtime|轮转起始模式并查实际 Worker|Auto=2，4 为超配|linux/idle-B-0、linux/runtime-B-10000|PASS|
|V20|并行收益与线程成本|同机同表比较，记录 schedstat 和切换|吞吐、写尾、查询尾分列，未外推四核|linux/runtime-B-10000|PASS|
|V21|会话阶梯与流式|逐帧消费和计数|1/4/8/16 点查、全读和接口，4/8/16 混读|linux/runtime-B-10000|PASS|
|V22|慢读、中断和持锁|限速、停读、首帧断开、锁内计时|FD 回收，其他会话可写，页锁分布独立记录|pause、linux/runtime-B-10000、linux/route-T-10000|PASS|
|V23|核对存储、依赖、候选历史风险|定界与无界写等待、全量候选调用|保留长读锁、全量复制和共享下一跳成本|memory/index-*、memory/route-*|PASS|
|V24|下发与溢出恢复|真实 ENOBUFS、ACK 故障和批量溢出|恢复两受管路由，保留外部路由|enobufs、extra/ack、linux/route-T-10000|PASS|
|V25|解析、格式化和分帧|按 T32/T33 测量点分别采集|点查解析与页读取、格式化分开计时|parse、linux/route-T-*|PASS|
|V26|判定 V33 是否有稳定版本差|同机 A/B/A 加独立 T 诊断|保留版本归因与逐请求调度不确定性|aba、diagnostic、extra.csv|NOT VERIFIED|
|V27|CurrentThread 混合 1800 秒|完整轮断言|1800.058 秒，5163 轮|soak-current|PASS|
|V28|双 Worker 混合 1800 秒|同负载|1800.394 秒，5144 轮|soak-2|PASS|
|V29|资源趋势和异常恢复|分块比较及检查 Ready|FD 中位数均 14，反复 Resync 后恢复|soak-*、stability.txt|PASS|
|V30|两模式各 50 次生命周期|逐次停止、恢复及内核清理|100 次正常恢复，退出任务数 0|soak-*、assembly|PASS|
|V31|三路由器两主机|双向协议、改路与链路恢复|Ping、TCP、UDP、网关变更、主备选路及路径恢复|history/topology.log、extra/association、soak-*|PASS|
|V32|查询压力下转发|四连接万路由全读与真实流量重叠|双向报文核对，四客户端均完成读取|peaks|PASS|
|V33|T0～T34 保留能力回归|复用 21 项与专项|21/21，fmt、两组 Clippy、Workspace、五模式通过|history/results、history/verify.log|PASS|
|V34|选配、装配、历史命令|16 构建、8 域、负向接线及 A/B|16 构建与 8 域通过，A/B 各 39 命令|history/selections.log、features、edges、assembly、extra/compat|PASS|
|V35|差分、持久化、查询及回放|固定种子与旧 Startup|Interface 500、Route 512、Forwarding 1000，恢复、前缀及分页通过|extra/{diff,replay-if,replay,diff-fwd,replay-fwd,prefix}、history/{startup,archive,verify}.log、product.log|PASS|
|V36|M3 演进可追溯|逐行保留历史口径|覆盖 T4 至 T35，分离历史与现测|[对照表](RS-T35-performance-evolution.md)|PASS|
|V37|ARM64 原生功能 CI|核对 runner 与 SHA|工具版 Verify 52943588110|rs-t35.json|PASS|
|V38|x86_64 原生功能 CI|核对 runner 与 SHA|工具版 Verify 52943588110，未作性能推断|rs-t35.json|PASS|
|V39|九报告与总体架构|核对容量、风险及结论|报告和架构章节已更新|[总览](RS-T35-summary.md)、[架构](../architecture/software-architecture.md)|PASS|
|V40|原始证据完整可复算|校验两层 SHA256 并重算 CSV|归档重算一致，分支待审核|SHA256SUMS、raw.sha256、metrics.csv、extra.csv|PASS|
