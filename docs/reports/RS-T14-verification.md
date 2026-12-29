# RS-T14 验收矩阵

证据索引均位于 [evidence/RS-T14](evidence/RS-T14/)。B 为[基线](evidence/RS-T14/baseline.log)及[远端记录](evidence/RS-T14/preflight.log)，I 为[源码增量和依赖](evidence/RS-T14/inventory.log)，F 为[正式产品功能测试](evidence/RS-T14/functional.log)，L 为[手工入口自动执行记录](evidence/RS-T14/lab.log)，S 为[混合负载](evidence/RS-T14/stress.log)，P 为[规模测试](evidence/RS-T14/scale.log)，C 为[双架构 CI 摘录](evidence/RS-T14/ci.log)。[测试程序](../../scripts/verify_router.py) 中断言失败会非零退出，F、P、S 的 PASS 标记在资源清理后输出。

|编号|结果|验证及证据|
|---|---|---|
|V1|PASS|B 远端 main 为 0f22a07，[基线 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52429590498)，默认 79、全特性 99|
|V2|PASS|B、C check-workspace 枚举六成员及边检查，I 产品增加依赖|
|V3|PASS|F、P Release nos-router 构建和进程 PID|
|V4|PASS|I client 独立依赖树，F 单独构建并去掉 CAP_NET_ADMIN 执行|
|V5|PASS|F --help、--version、显式路径及转发开关|
|V6|PASS|F 未知参数、缺路径和重复参数均退出 2|
|V7|PASS|F 三节点 startup=empty、Running 0，内核无 IPv4 地址或路径|
|V8|PASS|F cold start，逐节点核对 Save 内容和恢复后 Running|
|V9|PASS|F 短文件及校验位翻转均 Corrupt，原字节保留|
|V10|PASS|F 正确 CRC 下分别测试未知格式、非法 JSON、非法 MTU|
|V11|PASS|F 去掉 DAC 绕过权限读取 000 文件，另拒绝目录|
|V12|PASS|F 同一版本进入 Interface 与 RIB，统一保存及恢复|
|V13|PASS|[组装](../../products/router/src/product.rs)核对唯一写句柄，F 三表实际更新，C 历史写者测试|
|V14|PASS|I、F 单独进程各自管理自己的三个 Query 与配置|
|V15|PASS|产品入口检查，P 空载单线程，F 派发 4 主任务、退出 0|
|V16|PASS|F Interface sync=Ready 与实际地址核验|
|V17|PASS|F RIB sync=Ready，直连和静态匹配|
|V18|PASS|F Forwarding 观察版本、受管路径和协议核对|
|V19|PASS|L start 和 status，F 三个 UDS 实际应答|
|V20|PASS|F 独立客户端获得 nos-router 0.1.0、时间及来源|
|V21|PASS|F show system status 展示 Running 及三项同步状态|
|V22|PASS|F 三个 PID 同时运行，独立 Namespace|
|V23|PASS|F 各自 Socket 和 Startup，分别还原版本 7、1、1|
|V24|PASS|F 三批正式 CLI 命令及内核 main 表|
|V25|PASS|F diff、abort 后检查内核仍空，并发编辑期间检查旧路径|
|V26|PASS|F 每个节点接口和路由在一个 Candidate 中提交|
|V27|PASS|F 两轮逐项匹配 R1/R2/R3 共 3/4/3 条，P 扩展到 10002 条|
|V28|PASS|F 初次配置后 ping both True|
|V29|PASS|F a→b 和 b→a 各校验 65536 字节及响应|
|V30|PASS|F link12 shutdown、admin Down、撤回、双向中断及恢复|
|V31|PASS|F 删静态后 FIB 和内核缺失，重配恢复|
|V32|PASS|F 两个客户端并发，旧 Candidate 提交 Conflict，胜者可回滚|
|V33|PASS|F exit 回复 bye 后双向 Ping 通过|
|V34|PASS|F Save 时有未提交删除，文件与 Running 一致|
|V35|PASS|F 保持 Namespace，三进程重启无命令回放，恢复配置与路径|
|V36|PASS|F 未 Save 的删除已影响转发，文件未变，重启恢复旧路径|
|V37|PASS|F cold start 后 ping both True|
|V38|PASS|F cold start 后再次双向校验 TCP 内容|
|V39|PASS|F 限制 FD 导致 Interface 连接失败，非零退出，UDS 消失、任务归零、Startup 未改|
|V40|PASS|F、S SIGINT，正常退出并清理|
|V41|PASS|F、L、S SIGTERM，按依赖逆序退出|
|V42|PASS|F SIGKILL 后地址、路由和 Socket 留存，文件完整，再启动被拒|
|V43|PASS|F 活动与残留端点及普通文件受保护，历史地址保留，旧路由 Conflict 且退出后仍存在|
|V44|PASS|S 50 次重启均验证清理、恢复和路径|
|V45|PASS|S 原生 ARM64 300.149 秒、859 轮，无失败|
|V46|PASS|C ubuntu-24.04-arm 正式产品功能测试|
|V47|PASS|C ubuntu-24.04 正式产品功能测试|
|V48|PASS|C Debug、Release 与基线逐测试名比较，保留 99 项全特性及历史集成|
|V49|PASS|I、C Contract 无依赖、默认 Platform 集合相同、客户端与独立 Route 裁剪|
|V50|NOT VERIFIED|实现提交、脚本和双平台 CI 见 C。本文提交自身的 SHA、最终 CI 及干净工作区由提交后的交付回执核定|

故障测试的 PASS 表示满足保守保护语义。SIGKILL 后需人工核实遗留资源。功能脚本只在专有临时目录内隔离已知本轮被杀实例的端点，产品本身不会清理未知路径。
