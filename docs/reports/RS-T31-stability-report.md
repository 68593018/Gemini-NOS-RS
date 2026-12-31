# RS-T31 稳定性

最终版重用 tools/t29/network.py 与 stability.py。原始数据在 [raw.tar.gz](evidence/RS-T31/raw.tar.gz) 的 final/ 子目录。每个模式运行三路由器两主机，正常重启 r1 五十次，再连续增删静态路由、关闭及恢复链路、核查 RIB、FIB、协议 242 和网关，四个独立会话每轮共读 32 次直连前缀，周期双向 Ping。

|模式|持续秒|混合轮数|并发读次数|重启|退出残留|RSS KiB|PSS KiB|FD|
|---|---:|---:|---:|---:|---:|---:|---:|---:|
|CurrentThread|600.18|2314|74048|50|0|6604～6668|2690～2978|14|
|MultiThread 2|600.06|2277|72864|50|0|8772～8836|4746～5047|14|

资源按原脚本排除首个样本，两个模式末四分之一 PSS 中位数比首四分之一高 124.5 KiB。没有证明更长时间的内存上界。停止流程验证进程、套接字、协议 242 清理和 remaining_tasks。初版另有两组完整记录在包根目录，未计入上表。

## 冷启动

cold 在 10000 条静态路由下保存配置、等待真实载波后重启 20 次。每轮均发现单次 10002 项 RIB 批次，Forwarding 统计为 10000 writes、1 pass、2 dumps、1 overflow。20 轮共 20 次 RIB 订阅溢出，均由原有重比处理，Interface recoveries、Forwarding losses、ENOBUFS 和二次检查重试均为 0。每轮以 Ready 夹住内核和 FIB 读取。该试验使用逐请求诊断输出并与编译并行，fib_us 不能直接与历史无插桩极值比较，RS-T28 极值及 RS-T30 积压风险仍开放。

## 恢复

extra 保留初次发现竞争、启动溢出、外部偏离、运行期 ENOBUFS、恢复期间再提交、配置溢出、重用 ifindex、停机和冷启。unknown.log 在成功发送 SETLINK 后对接收系统调用注入 ETIMEDOUT。unknown.csv 记录写一次、撤回及恢复共 22 行（10 个 dummy 加 lo），后续操作正常。未把 ACK 等同于 Oper。

差分使用种子 314242，保存 EVENT 和 CHECK。每批按命令预期重建两端口配置及路由集合，核对 Running、独立 iproute2、Interface、RIB、FIB 和内核 main/local。首次执行和按日志重放均完成 500 批。随机空间为两个端口的管理状态、MTU、地址增删与前缀变化，另测的同网段唯一主地址更换失败，见[限制](RS-T31-known-limitations.md)。
