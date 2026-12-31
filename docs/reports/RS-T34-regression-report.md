# RS-T34 回归与稳定性

原始日志均在[证据包](evidence/RS-T34/raw.tar.gz) 的 raw/。按 T33 既有口径复用历史入口覆盖 T0 至 T33 的保留能力。没有重新执行每个历史研发实验或重判旧编号。

|范围|结果|原始日志|
|---|---|---|
|历史 21 项|21/21，包括 verify、selections、capabilities、public-release、benchmarks、五项业务与平台功能、两项日志检查、router、topology、五种 Runtime、startup、archive|history/results|
|工程|fmt、两组 Clippy、Workspace 默认及全特性 Debug/Release 测试、文档与业务选配检查通过|history/verify.log|
|选配|16 个闭包和构建，8 种管理域各 2 个测试，3 种无效 feature 拒绝，4 种错误接线按指定错误码拒绝|history/selections.log、features、edges|
|存储|Patricia 9 项含百万节点，配置故障 5 项，类型边界 16 项，前缀 5 项，RIB/FIB 页及续帧测试通过|history/nodes.log、history/faults.log、history/compile.log、extra/prefix、history/verify.log|
|配置|T18 兼容及归档、离线格式转换、统一提交、冲突重试、回滚、保存失败隔离、冷启动丢弃未保存变更、百万配置检查通过|history/startup.log、history/archive.log、conversion.log、public.log、product.log、complexity.log|
|Interface|种子 314242 的 500 事件及独立回放，替代路径、重建及无关变化通过|extra/diff、extra/replay-if、extra/association|
|Route|增量参考计算 512 步，10K 单删、增、改核对 Linux 和点查|extra/replay、extra/scale|
|Forwarding|种子 304242 的 1,000 事件与独立回放，ACK 丢失、恢复及清理通过|extra/diff-fwd、extra/replay-fwd、extra/ack、history/forwarding.log|
|管理与流式|A/B 各 39 种命令，旧 Startup 恢复一致，终端补全与恢复、管道错误和断开通过。停读时 FD 从 14 至 15 再回到 14，其他会话可读写|extra/functional、extra/compat、client、pause、perf|
|生命周期|非法路径、下游先启动、上游故障、重复准备，五模式 smoke 均通过|assembly、history/runtime-*.log|
|真实 Linux 拓扑|三个 Router 进程及两主机分别在独立 netns，双向 Ping，TCP 各 65536 字节，UDP 各向 1024 字节，外部路由保留|history/router.log、history/topology.log|

## 混合长稳

复用 T33 入口与 T29 stress，每种模式重启 r1 50 次后运行 600 秒。每轮增删静态路由、关闭和恢复链路、核对 RIB/FIB/内核，新增时四个会话各查询八次，周期性双向 Ping。正常停止需返回零、socket 消失、协议 242 路由清除、Runtime 结束、remaining_tasks=0。

|模式|秒|轮次|查询数|正常重启|残留任务|FD|线程|
|---|---:|---:|---:|---:|---:|---:|---:|
|CurrentThread|600.02|2854|91328|50|0|14|1|
|MultiThread 2|600.03|2846|91072|50|0|14|3|

见 soak-current、soak-2 和 stability.md。末四分之一相对首四分之一 RSS 中位数变化为 +16 和 0 KiB，PSS 为 +196 和 +151 KiB。与编译及其他回归并行，不能推断长期泄漏率。正式配对测量在负载结束后独立运行。

## 证据解释

runner-collision 记录初次临时脚本与其生成文件同名，edges-incomplete-path 记录初版编译探针漏传间接库搜索目录。修正脚本名与路径后完整重跑，分别见 extra.log 和 edges。负向编译中的预期错误由脚本断言。普通单测中标为 ignored 的专项仅按独立调用日志认定。T31 V32 继续 FAIL。

统计初次解析把运行模式头当成样本，见 initial-parser。修正为跳过 affinity 元数据后用原始数据重算，未过滤任何正式测量。生产实现双架构 [Verify 52922355282](evidence/RS-T34/ci.json) 通过，补充选配测试与报告的最终推送另由远端 CI 绑定。
