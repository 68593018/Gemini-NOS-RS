# RS-T33 验收矩阵

以下编号独立于历史矩阵。证据相对 [归档](evidence/RS-T33) 或其中的 [原始日志](evidence/RS-T33/raw.tar.gz) 解压目录 raw。生产源码对应 08a7fa0，补充测试与脚本从 2e4c801 开始。测试命令见[复核说明](../../tools/t33/README.md)。性能项核验实测与退化分析，具体数字和样本量以 CSV 为准。

|编号|验收条件|测试方法|实际结果|原始证据|状态|
|---|---|---|---|---|---|
|V1|T32 正式审核及关闭|核对用户裁决和分支验收|CONDITIONAL READY，CLOSED WITH KNOWN LIMITATIONS|[审核](RS-T32-architecture-review.md)、t32.json|PASS|
|V2|快进与基线|核对远端及提交祖先|main 与 T33 起点同为 e11e651|refs、host|PASS|
|V3|合入后双架构|核对 main Verify SHA 及两任务|52885616457 均成功|main.json|PASS|
|V4|历史限制不变|逐项对照 T31/T32|400 ns、语法和注册限制保留，T31 V32 FAIL，V2、V45 NOT VERIFIED|[限制](RS-T33-known-limitations.md)|PASS|
|V5|利用既有有序页|核对差异和前缀测试|Storage 无改动，沿用 OrderedReader::page|extra/prefix、platform/src/data/reader.rs|PASS|
|V6|RIB 独立分页|实际 writer 填表，对照 range|rib_pages 一致|recovery、route/src/lib.rs|PASS|
|V7|FIB 独立分页|确认表同样差分|fib_pages 一致|recovery、forwarding/src/lib.rs|PASS|
|V8|大小有界|输入 0、1025、usize::MAX 和 1024|非法拒绝，边界接受|recovery、pages33.rs|PASS|
|V9|正确指示 More|恰满及有后继对比|仅实际存在额外行时返回末键|recovery、pages33.rs|PASS|
|V10|按键后继定位|审计 walk 下界并测 P11|无跳过计数或重扫，首中尾均返回目标数量|patricia.rs、memory.csv|PASS|
|V11|删除末键仍能续读|先取四行再删除第四键|严格推进，未遗漏下一键|recovery|PASS|
|V12|无快照、索引、服务端游标|审计读者、会话和写者|续读键仅存在当前调用，写者不变|[分页](RS-T33-pagination-design.md)、session.rs|PASS|
|V13|声明式解析和业务边界|核对全表与指定前缀分支|两条无参命令进入业务分页，管理层未访问表|management/src/cli/mod.rs、extra/functional|PASS|
|V14|整表分批|逐帧核对条数及终帧|1K 为 4 帧，10K 为 40 帧|perf P1、P2|PASS|
|V15|历史输出及单一表头|逐帧核对表头，比较客户端行数和行摘要|两版静态行 SHA-256 相同，只有首帧含表头|perf display-route、display-fib|PASS|
|V16|客户端及时显示|控制首帧后暂停发送|终帧前已读出首行|client normal|PASS|
|V17|业务中途不可用|切换 watch 状态、注入失败和恢复|RIB、FIB 返回错误，恢复后可重新读取|state、unit、client error|PASS|
|V18|异常终止可识别|缺终帧、错 id、断管|客户端均非零退出|client|PASS|
|V19|短命令原单帧|检查点查与配置|P10 单帧，configure terminal 和 abort 可连续执行|perf、extra/compat|PASS|
|V20|帮助补全及批处理|PTY 和脚本验证|Tab 和终端还原通过，非交互逐批输出|extra/functional、client、perf|PASS|
|V21|锁只覆盖有限读取|计时守卫及核对调用先后|读取返回后再格式化，网络等待未进入读锁|trace、trace-build、业务 cli.rs|PASS|
|V22|无全表结果缓冲|审查克隆、格式化和写循环，测内存|单批最多 256 行和一行探测，发送前无后续读取|memory.csv、perf P5、session.rs|PASS|
|V23|背压有限|暂停 10K 客户端并统计已读取页数|页面计数停止增长，断开未读完 40 页|trace bounded|PASS|
|V24|取消释放连接|首帧后关闭并检查 FD|服务端释放，失败写不再读下页|perf P9、unit|PASS|
|V25|慢读不隔断其他会话|暂停后并行点查与删除|点查成功，删除可见，超时后 FD 恢复|pause、perf P8|PASS|
|V26|服务停止无残留|在未读完 FIB 时发 SIGTERM|退出 0，套接字清除，remaining_tasks=0|pause stop、nos_lab.py|PASS|
|V27|空表和单条|两类 reader 对照零及一行|顺序及末页正确|recovery|PASS|
|V28|不足、整页、跨页|八种合法大小与 0 至 7 条交叉|静态全序一致，无重复遗漏|recovery|PASS|
|V29|默认、同址异长及边界|/0、/1、/32、间断及最大键|顺序和尾后空页符合预期|recovery|PASS|
|V30|动态弱一致|增删改及末键前后插入|已过新键跳过，后方更新可见|recovery、perf P6|PASS|
|V31|批量和接口联动|并发批量 32 条和链路切换|页间边界递增，恢复后内核与点查匹配|perf P7、P12、writers|PASS|
|V32|订阅溢出恢复|容量 1 批量变更并 resync|两表均报告 ResyncRequired，恢复后续读成功|recovery、pages33.rs|PASS|
|V33|四种内存规模与五档页长|完整遍历并比较读锁与吞吐|各组合一次预热及五轮，默认 256|memory.csv、[分析](RS-T33-performance-report.md)|PASS|
|V34|百万行后继效率|测三种下界各 100 次|尾部按键定位，详细分位见 tail|memory.csv|PASS|
|V35|Linux 1K/10K 全表及点查|同 Startup 交替 A/B|P1 至 P5、P10 完成，含首批与总时间|perf、linux.csv|PASS|
|V36|四读并发写|单条、批量和链路变更|获得直接写入及产品收敛 P99|memory.csv、perf P6、P7、P12|PASS|
|V37|阶段、慢读和取消|读锁、读取、格式化残差、发送和客户端计时|分段与完整链路均留样，P9 为 FD 回收代理值|trace、perf、linux.csv|PASS|
|V38|资源及退化分析|CPU、RSS、PSS、峰值和分轮比较|按轮核对完整吞吐和点查，保留 Report 风险|rounds.csv、[性能](RS-T33-performance-report.md)|PASS|
|V39|历史入口及选配构建|T27 调用 T22 和 T19|21 项及产品选配结果通过|history/results、history/selections.log|PASS|
|V40|历史 39 种 CLI 和配置冷启动|逐条双版执行并交叉加载|A、B 各 39 条，Running 一致|extra/compat、history/startup.log|PASS|
|V41|三个业务增量回归|Interface、Route、Forwarding 差分和 10K 单条操作|500 加回放、512 步、1000 事件、ACK 和增删改通过|extra 下 diff、replay-if、replay、diff-fwd、ack、scale|PASS|
|V42|运行模式及真实组网|五种模式、三路由器两主机|current、1、2、4、auto 通过，Ping/TCP/UDP 通过|history/runtime-*.log、history/topology.log|PASS|
|V43|两种 600 秒长稳|CurrentThread 与 2 Worker 混合压力|600.04 秒及 600.03 秒，分别 2004 和 1982 轮|soak-current、soak-2、stability.md|PASS|
|V44|至少 100 次启停及清理|两模式各 50 次重启并断言退出|100 次，最终均为 0 任务，FD 保持 14|soak-current、soak-2|PASS|
|V45|格式、Clippy、Workspace|执行历史 verify 入口|fmt、Clippy 及 Workspace 通过|history/verify.log、lint、recovery|PASS|
|V46|ARM64 原生 Verify|核对提交、架构与所有步骤|实现版 Verify 52886340491 成功|ci.json 的 ubuntu-24.04-arm|PASS|
|V47|x86_64 原生 Verify|同上|实现版 Verify 52886340491 成功|ci.json 的 ubuntu-24.04|PASS|
|V48|文档、复核证据与审核边界|检查九份报告、架构、示例、脚本及摘要|原始归档可重算三份 CSV，分支待审，未合入 main|SHA256SUMS、[复现](../../tools/t33/README.md)、refs|PASS|
