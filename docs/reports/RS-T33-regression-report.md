# RS-T33 回归报告

沿用 T27 build、check、regression，经 T22 预编译及 T19 入口回归历史能力。另按 T28 至 T32 的原有工具补充。以下路径相对[原始包](evidence/RS-T33/raw.tar.gz)中的 raw。历史入口覆盖的检查全部通过，不等同于重判每一项历史限制。

|范围|实际结果|证据|
|---|---|---|
|历史入口|21/21 通过，覆盖 verify、selections、capabilities、public-release、benchmarks、linux、interface、route、forwarding、management、check-forwarding、check-management、router、topology、五种 runtime、startup、archive|history/results、regression|
|工程与产品|fmt、两组 Clippy、Workspace、各业务选配、文档测试、release 构建通过|history/verify.log、history/selections.log|
|存储、订阅、配置|Patricia、故障和恢复、转换、配置数据流、百万配置增量通过。compile.log 中负向编译失败是预期断言|history/nodes.log、history/faults.log、conversion.log、public.log、complexity.log|
|版本与持久化|T18 对照、归档和 T32 到 T33 的 Startup 冷启动通过|history/startup.log、history/archive.log、extra/compat|
|Interface|500 事件加回放，替代路径、重建和无关事件通过|extra/diff、extra/replay-if、extra/association|
|Route 与 Forwarding|512 步增量回放，1000 事件与 ACK 测试，五项前缀测试通过|extra/replay、extra/diff-fwd、extra/ack、extra/prefix|
|10K 路由|单条删除、新增、修改核对版本、点查和内核，四会话混读见性能报告|extra/scale、perf|
|CLI|A、B 各 39 种历史输入，帮助、TTY Tab、终端恢复和管道通过|extra/compat、extra/functional、client|
|Runtime 与拓扑|CurrentThread、MultiThread 1、2、4、Auto 均通过。三路由器两主机独立 Linux 网络命名空间，双向 Ping、TCP 65536 字节、UDP 每向 1024 字节通过|history/runtime-*.log、history/topology.log|
|双架构|main 52885616457 和生产实现 52886340491 均成功|[main](evidence/RS-T33/main.json)、[实现](evidence/RS-T33/ci.json)|

## 混合长稳

复用 T29 脚本，每个模式先正常重启 50 次，随后在静态路由增删、接口关闭恢复、内核核对及周期 Ping 中并发四会话点查。大表全读另在 P1～P12 验证。退出检查包括正常返回、socket 消失、remaining_tasks=0 和协议 242 路由清除。

|模式|秒|轮数|点查|重启|最终任务|FD 范围|线程|
|---|---|---|---|---|---|---|---|
|CurrentThread|600.04|2004|64128|50|0|14–14|1|
|MultiThread 2|600.03|1982|63424|50|0|14–14|3|

见 soak-current、soak-2 和 stability.md。两模式末段相对首段 PSS 中位数增加 242 和 220.5 KiB，RSS 中位数分别下降 24 和 64 KiB。有限观察期无法排除更慢的增长。T31 V32 仍为 FAIL，未纳入本次阻断项。
