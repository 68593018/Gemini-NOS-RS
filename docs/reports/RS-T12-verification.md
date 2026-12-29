# RS-T12 验收矩阵

[证据目录](evidence/RS-T12/)内用下列文件名定位。F 为 [functional.log](evidence/RS-T12/functional.log)，含实际三节点和独立故障探针。R 为 [verify.log](evidence/RS-T12/verify.log)。S 为 [stress.log](evidence/RS-T12/stress.log)，K 为 [scale.log](evidence/RS-T12/scale.log)。单元测试的断言见 [生命周期测试](../../crates/network/src/forwarding/lifecycle.rs) 和 [路径测试](../../crates/network/src/forwarding/kernel.rs)。CI 对归档提交的复核信息随最终交付消息提供。

|编号|结果|观测与判据|
|---|---|---|
|V1|PASS|preflight.log 远端 f507798，基线 CI [52422805085](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52422805085) 成功。baseline.log 与本机 baseline-recheck.log 为 93 项。R 的 preserved 同名对比通过|
|V2|PASS|R confirmed_path_uses_rib_types 实例化 FibTable 键、行及名称|
|V3|PASS|同测试构造 Entry、NextHop、Source，F 逐行比较实际 FIB.path 与 RIB|
|V4|PASS|R 六成员依赖、独立 forwarding check、cargo tree。默认及 route 无 Netlink|
|V5|PASS|F kernel_lifecycle 模拟表先到、旧 Ready 版本和状态合并，错误版本写入为零|
|V6|PASS|R empty_rib_validity_reconnect_and_abort 在 Starting 等待，F 写表后仍等待|
|V7|PASS|F kernel_lifecycle 在 Computing 断言已确认行存在|
|V8|PASS|同探针 Waiting 时查询 FIB 缺失且实际 main 无 242|
|V9|PASS|同探针恢复 Ready，重新持有一条路径|
|V10|PASS|R 空表版本 0 在 Ready、Waiting、Stopped 之间切换|
|V11|PASS|F rebound Report，换表后版本回到 1 并安装|
|V12|PASS|F 三个 check 结果 3/4/3，差异为零|
|V13|PASS|linux.log RS-T9 功能回归，F 真实新增、撤回和调用方开启转发|
|V14|PASS|F 各节点两条直连逐项核对网关、前缀、OIF、协议和 metric|
|V15|PASS|F 初始写次数 1/2/1，均等于静态数|
|V16|PASS|F after stop 每台仍保留两条 proto kernel|
|V17|PASS|F history and local 验证真实 127/8 仅在 local。R connected_needs_unique_matching_main_path 使用多候选及不同 OIF 快照|
|V18|PASS|F 三台实际 main 共四条 proto 242 metric 4242|
|V19|PASS|F change 更换网关及出接口，实际回读经 lan。精确删除后 EXCL 新增，存在短暂中断|
|V20|PASS|F delete，R1 linux_static=0 且双向不通|
|V21|PASS|F special，默认和 203.0.113.1/32 共增两项，ip route 分别断言|
|V22|PASS|F cut 端仅一条直连，R2 down 仅一条静态及一条直连|
|V23|PASS|F heal 与 R2 up 恢复及双向 Ping|
|V24|PASS|F candidate 追加较优网关 10.0.12.2，实查切回 link12|
|V25|PASS|F cleanup failure 留下一条同协议同属性历史行，新实例零写并报告冲突|
|V26|PASS|F 两轮外部 proto 77 在停止重启前后逐字比较，S 多轮复测|
|V27|PASS|F conflict 的 diff=1，目标无 FIB，重启后 writes=0|
|V28|PASS|F 外部删除后轮询实际路由恢复，再外部替换并检查冲突|
|V29|PASS|F overflow and per-path rejection，内核 errno 101，同批另一条成功|
|V30|PASS|F 确认失败项不入表，独立 Linux socket 比较路径集合|
|V31|PASS|F 合并 Waiting 和 Ready 后写次数不变，外部冲突零写|
|V32|PASS|F 容量 1 超限后读取两条期望，K 多次 overflows 全量恢复|
|V33|PASS|K 实际 ENOBUFS 105，累计四次失同步后收敛。R 注入连接失败并恢复|
|V34|PASS|F 和 S 每轮 burst 50 次配置变化，最终逐路径一致|
|V35|PASS|F Query 的 report、all、get、application 和 differences 均有断言|
|V36|PASS|F 正常 diff=0，外部冲突 diff=1，失败和 local 缺项可查|
|V37|PASS|F、S 重启及停止。探针批量期间发停止，最终剩余零。另注入清理连接失败|
|V38|PASS|F route-restart，实际 Route Task 停止撤空，换表重启后 3 项恢复并双向 Ping|
|V39|PASS|F 五个独立命名空间，三套接口与路由 dump，结束 removed|
|V40|PASS|F ping a b 和 b a 在正常与故障时分别为 True 和 False|
|V41|PASS|F 两条独立 TCP 连接各校验 65536 字节及应答|
|V42|PASS|F link12、link32 断开和恢复，分段时间见稳定性报告|
|V43|PASS|F 删除后 rollback，恢复路由与双向 Ping，修改下一跳后再次回滚|
|V44|PASS|S 满 300 秒，分析见 analysis.log，停止后 FD 回基线、Task 归零、命名空间删除|
|V45|PASS|K 100、1000、10000 条静态真实安装、单变更、撤回，memory.log 独立内存计算|
|V46|PASS|本机 aarch64 及 CI 作业 162172454232，R、F、S、K 及历史 linux/interface/route.log|
|V47|PASS|[ci.log](evidence/RS-T12/ci.log) x86_64 作业 162172453742 构建、三节点双向 TCP、隔离探针全部通过|
|V48|PASS|R 默认 79、全特性 97，Debug 和 Release。独立权限探针另跑 1 项|
|V49|PASS|R check-workspace 和 cargo tree，inventory.log 文件差异。生产 Network 不依赖第三方 Netlink 类型、命令行或配置路由输入，保留后续拆分规划|
|V50|NOT VERIFIED|本文件入库时最终 SHA 和 Run 尚未生成。最终交付消息按最终 SHA 复核，不能使用实现提交的 Run 代替|

## 复现及额外边界

从仓库根执行 scripts/verify.sh。依次运行 scripts/{linux,interface,route}-test.sh functional，再执行 scripts/forwarding-test.sh 的 functional、scale 和 stress 三种模式，分别保存标准输出及错误。用 python3 scripts/check-forwarding.py 后接三个日志路径进行独立判定。纯内存运行 cargo run --release --locked -p nos-network --features route --example route-scale。普通 cargo test 忽略需要 sudo 隔离的 kernel_lifecycle，functional 使用临时 runner 在 unshare -n 中单独执行。

FIB 公共表锁中毒实注 **NOT VERIFIED**。默认具体表不能通过公共 API 任意注入写锁 panic，未改 Data Core。真实同索引同名接口被原样复用、外部并发逐属性完全相同替换、进程断电后的恢复 **NOT VERIFIED**。路径快照单测仅覆盖索引复用后接口改名。真实多候选的完整 Linux 选路行为不在本阶段范围。
