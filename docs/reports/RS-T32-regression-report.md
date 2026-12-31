# RS-T32 回归报告

范围沿用 T31 的历史回归入口。scripts/t27.sh build、check、regression 调用 t22-regression.sh 和 t19-regression.sh。补充 T28 前缀、T29 回放、T30 ACK 与内核差分、T31 接口差分及混合长稳。早期阶段通过保留测试清单和现行入口覆盖，没有重做每个历史里程碑的所有专项性能实验。详见 [原始包](evidence/RS-T32/raw.tar.gz) 与[复核步骤](../../tools/t32/README.md)。

## 生产版本核对

最终业务二进制哈希 db1d2915a1a48da4aeb4eddc7a4c92566ff0a05784e72a63680666898e1874a4，同时见 final/host、final/hashes 和 binaries。归档中 final/ 为 15300a9 生产代码复测。根目录同名早期日志来自索引调整前，仅作过程记录。history/ 为全套历史入口，loaded/ 为带编译与长稳干扰的对照。

|项目|实测|raw/ 下证据|
|---|---|---|
|命令兼容|A 和 B 各执行清单中 39 项，A 保存后 B 冷启显示相同 Running|final/compat|
|会话|非法命令、接口查无结果、半帧断开与另三连接同时发生，候选没有提交。伪终端实际 Tab 及属性恢复成功|final/functional|
|配置|旧档转换保留原件、版本和坏值拒绝。冲突原子性、失败重试、跨表历史、回滚、保存失败和未保存冷启检查通过|final/conversion.log、final/product.log、final/tables.log|
|接口|500 批差分与相同序列重放。备用路径、接口重建和无关 MTU 验证通过|final/diff、final/replay-if、final/association|
|路由|增量差分 512 批，5 个前缀集成测试通过|final/replay、final/prefix|
|下发|1000 批对照独立 Linux 路由及外部所有权，专用 namespace 执行 r2_ack。普通 lib 测试中 ignored 的 kernel_lifecycle 由 forwarding-test.sh 单独执行|final/diff-fwd、final/ack、history/forwarding.log|
|万路由|冷启、单查、全表、四读、删除、新增、更换网关、链路 Down/Up 后核对内核和 RIB/FIB。单条增、删、改到 FIB 观察值分别为 0.541、0.968、0.515 ms，仅为并行负载下正确性样本|final/scale|
|CurrentThread|600.11 秒，2390 轮，76480 次读，重启 50 次，退出残留 0|final/soak-current|
|MultiThread 2|600.03 秒，2383 轮，76256 次读，重启 50 次，退出残留 0|final/soak-2|

长稳沿用 network.stress，在每次增加路由时同时启动四个读取独立直连前缀的会话。每轮还改变接口管理状态并删除路由，检查主机 Ping、业务查询和内核路径。停止检查正常退出码、UDS 清理、remaining_tasks=0、Runtime 结束及协议 242 路由清理。两种模式 FD 均为 14，线程分别为 1、3。完整资源范围见 final/stability.md。

## CI 和历史校验

[main 52878026483](evidence/RS-T32/main.json) 双通过。T32 的 52878656200 和 52879133504 在 Workspace verification 失败，注解见 raw/ 下对应作业编号 JSON。失败位置为 scripts/check-linux.py 的历史清单检查。原 cli::forwarding::tests::separate_application_and_withdrawal_errors 迁到 forwarding::cli::tests 下，断言保持，测试内只调整 State 的导入。检查器只归一化该条完整名称，保留原有 Counter 差集和测试数要求。修正后的 [52879507129](evidence/RS-T32/ci.json) 在两个原生 runner 完整通过，包括 Workspace、选配、M2、五种调度模式及 T15、T22～T29 检查。T31 V32 保留 FAIL，详见 [未关闭项](RS-T32-known-limitations.md)。

## 历史入口实测

history/results 共 21/21。history/verify.log 记录 fmt、默认与全特性 Clippy 和四组 Workspace Tests，每组通过 186 项，旧清单分别保留 79、99 项及 T16 的 102 项要求。history/selections.log 的 16 组依赖闭包与构建通过。history/topology.log 记录三路由器、两主机与双向 Ping、65536 字节 TCP、1024 字节 UDP。history/runtime-{current,1,2,4,auto}.log 记录五种运行模式。history/startup.log、history/archive.log 记录旧版文件的转换与归档恢复，恢复后对照 Running、RIB、FIB、Linux。
