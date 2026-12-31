# RS-T31 验收矩阵

**正式裁决 CONDITIONAL READY，CLOSED WITH KNOWN LIMITATIONS**。V32 是可重现的跨层一致性失败。原始记录相对 [raw.tar.gz](evidence/RS-T31/raw.tar.gz)，CSV、CI、引用与校验和在[归档目录](evidence/RS-T31)。history 指 regression/history，T30 指 [closure](evidence/RS-T30/closure)。每行结论仅限该行条件，未覆盖的历史事项保持开放。

|编号|条件|方法|实际结果|原始证据|结论|
|---|---|---|---|---|---|
|V1|T30 快进前核实引用与 CI|ls-remote 和作业回执|7eee16e、5334484 和 52861325572 一致|T30/before.refs、final.json|PASS|
|V2|保留历史限制与未核实编号|核对 T30 V2 和限制清单|继承开放状态，正式编号原文仍缺|T30/matrix、RS-T30-known-limitations.md|NOT VERIFIED|
|V3|合入后两架构成功且 main 干净|查 main 提交和作业|52868073660 全部成功，关闭 T30|T30/after.status、after.refs、merged.json|PASS|
|V4|T31 从该 main 建立|检查祖先及差异|53344841 是首个审核记录提交的父提交|refs、production|PASS|
|V5|只修改允许的生产代码|git diff 与工作区检查|Interface 2 个文件，Linux 3 个文件|production、regression/workspace|PASS|
|V6|配置按键读取|检查 next_with 和单键调用|无全量配置读取，init 以外只持变化键|lib.rs Intent.refresh、traceB1000.log|PASS|
|V7|同键合并|连续提交 100 次|内核只写一次|extra V17|PASS|
|V8|Admin 只改开关|跟踪 up、down|每次 1 次 SETLINK|structure.csv|PASS|
|V9|MTU 只改 MTU|跟踪 mtu 并核表|1 次 SETLINK，更新 1 行|traceB1000.csv、traceB1000.log|PASS|
|V10|地址增删无多余写|跟踪 add、delete|各写一次，删除前 1 次索引检查|structure.csv|PASS|
|V11|多地址隔离|增加、回滚、借用外部地址|已有地址保留，主地址保护生效|extra V14、V15、V24、V25|PASS|
|V12|批量变更只写目标|改 10、100 个接口|1000 规模分别 10、100 行|traceB1000.csv、B-1000-*.csv|PASS|
|V13|Admin 与 Oper 分离|单测状态码和核对真实 operstate|未知、Down、Up 分开，真实行与内核相符|history/verify.log、diff|PASS|
|V14|外部状态不反复写|外部 Down、MTU|观测 Failed，写计数不变|extra V20、V21、V24|PASS|
|V15|地址事件定位|外部增删和回滚|仅目标接口的地址集合变化|extra V14、V25|PASS|
|V16|重命名释放旧名|改名再删除|旧名不存在，新名可查询|extra V22、V23|PASS|
|V17|ifindex 重用无旧所有权|删除、重建、重复使用 80|新设备重新应用，取消配置正确移除地址|extra T31 restore|PASS|
|V18|回声不重复写|按系统调用计数|单地址更换 1 加 1 删，无重复写|structure.csv、traceB10.log|PASS|
|V19|无普通全量发现|按请求字段区分范围|四种规模单键全量 GETLINK、GETADDR 均为 0|structure.csv|PASS|
|V20|唯一写者|检查 Manager、写句柄和产品装配|仍为原任务内单一写句柄|production、lib.rs Manager|PASS|
|V21|单键只更新对应表项|核对 writes 和 updates|单接口一次更新，其他接口无发布|B-1000-*.csv|PASS|
|V22|重复事件不增加版本|重复相同 Link|版本和更新数均保持 1|history/verify.log duplicate_events|PASS|
|V23|重复配置零开销写路径|重复相同 Settings|无新配置版本、写入或发布|extra V24、structure.csv noop|PASS|
|V24|批量使用 apply_batch|检查调用点和批量计数|每批合并后一次非空提交|lib.rs publish、traceB1000.csv|PASS|
|V25|I/O 不持表锁|检查访客和提交边界|next_with 闭包仅更新 Intent，publish 同步执行|lib.rs、reconcile.rs、production|PASS|
|V26|Down 和 Up 联动|批量共享网关切换|撤销及恢复实际出口|link-B-1000-*、link-B-10000-*|PASS|
|V27|IPv4 增删与前缀长度变化|独立五层核验|随机 500 批及回放通过，含第 82 批|diff、replayed、diff-timeout|PASS|
|V28|接口重建更新下一跳|删除并重建同名空设备|ifindex 从 4 变为 5，FIB 已更新|association|PASS|
|V29|直连与 local 仍由 Linux 维护|核对 main、local、RIB、FIB|本地地址由 Linux 保留，直连未按静态写入|diff、association|PASS|
|V30|备用出口与无关 MTU|切换两网关并修改其他接口|出口切换正确，MTU 变化未增加 RIB 版本或下发数|association|PASS|
|V31|静态正常路径零内核查询|原 ACK 用例及范围核对|初始 dump 后单键操作未新增 dump|ack、production|PASS|
|V32|同网段唯一主地址替换后 FIB 与内核一致|将 .1/29 改为 .3/29|A、B 的静态路由均从内核消失，FIB 仍存在|renumber-A、renumber、secondary|FAIL|
|V33|冷启动恢复配置|保存、重启并变更外部 MTU|恢复保存值，未接管既有地址|extra V19、V33|PASS|
|V34|配置溢出可恢复|订阅 256，增删 257 键|应用结果数从 258 回到 1|extra T31 config overflow|PASS|
|V35|ENOBUFS 真实失步|阻塞读者并制造 2048 次操作|进入 Lost、撤回后恢复|extra V27|PASS|
|V36|恢复中再次提交|Lost 时提交 MTU|恢复至 1431，再改回 1500|extra T31 commit|PASS|
|V37|不存在、重复与明确失败|非法配置、地址保护、缺失接口|失败可见且保留已成功字段|extra V13～V15、linux|PASS|
|V38|未知结果与取消|SETLINK 发送后注入 ACK 接收超时，另测取消重开|1 次写入，撤回后重新发现并确认，取消用例通过|unknown、unknown.csv、unknown.log、extra V28|PASS|
|V39|至少 500 批随机差分|种子 314242，逐批独立核验|完成 500 份五层记录|diff|PASS|
|V40|原事件可重放|按 EVENT 再执行|500 批原序列均通过|replayed|PASS|
|V41|10 至 1000 接口真实 A/B|1 轮预热、5 轮正式|四档均完成|paired、timing.csv|PASS|
|V42|单键成本不随无关总量线性增长|对比四档 MTU、地址和调用次数|写入量稳定，全量请求为 0|timing.csv、structure.csv|PASS|
|V43|感知、差异、Netlink、发布分段|临时源码逐段计时|决策段排除 Linux 调用、事件 drain 和写计数，含剩余控制流|delta-*、stages-*、timing.csv|PASS|
|V44|Interface 至 RIB、FIB 及资源|记录发布时钟和进程采样|见性能表|impact-*、normal-*、timing.csv|PASS|
|V45|T29、T30 回归|回放、ACK、内存单键、万路由|正确性复测，精确历史耗时等价未证实|regression/replay、memory、scale-*、normal-*|NOT VERIFIED|
|V46|万路由冷启 20 轮|重启核对版本与内核|见稳定性报告|cold|PASS|
|V47|双模式各 600 秒和 100 次启停|复用 network.stress|每模式重启 50 次，退出残留为 0|final/soak-*、final/stability.md|PASS|
|V48|四会话和全部运行模式|压力读及五种 smoke|CurrentThread、1、2、4、Auto|history/runtime-*.log、final/soak-*|PASS|
|V49|真实三路由器两主机|双向 Ping、TCP、UDP|组网转发通过|association、history/topology.log|PASS|
|V50|历史脚本和产品选配|运行 T27 check、T22 至 T19 回归与追加 T28～T30 检查|21 项全部通过，见兼容性报告|regression/result、history/results|PASS|
|V51|ARM64 CI|核对实现及测试提交|1c8aad97 Verify 52871094201 作业 163676463770 成功|ci.json|PASS|
|V52|x86_64 CI|核对实现及测试提交|1c8aad97 Verify 52871094201 作业 163676464253 成功|ci.json|PASS|
|V53|格式、Clippy、Workspace|verify.sh、all-targets 全特性|见兼容性报告|history/verify.log、final-clippy|PASS|
|V54|九份报告和总架构|检索交付树|说明覆盖正常、异常和阻断项|docs/reports/RS-T31-*、software-architecture.md|PASS|
|V55|证据可复算|校验哈希并重算两份 CSV|见离线复核工具|SHA256SUMS、tools/t31/verify.py|PASS|
|V56|最终远端和 CI 绑定且工作区干净|切分支前 git status --porcelain 无输出，核对远端及 Verify|da47470，52874402611 双成功|[引用](evidence/RS-T32/refs)、[作业](evidence/RS-T32/t31.json)|PASS|
