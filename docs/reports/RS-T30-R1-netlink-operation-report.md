# RS-T30-R1 Linux Netlink 操作验证

## R2 当前结论

R1 07～10 的覆盖和等值重建删除两类反例仍成立。RS-ADJ-35 将这类外部写者明确列入部署违规。RS-ADJ-36 批准直接 Replace。下文实验 03 的 NotFound(None) 来自兼容接口，不能作为新接口行为证据。

R2 只复用夹具补测新接口。见 [netlink.sh](../../tools/t30/r2/netlink.sh) 和 R2 原始包 direct。独立内核观察进程另行统计 NEW 与 DEL。一次修改只收到 NEW，外部不同 metric 项保持。该观察与单次请求代码相符，无法推出 Linux 提供创建者比较。

## 以下为原阶段记录

**安全检查失败。** 测试程序成功复现不安全操作。没有将测试成功计为 Forwarding 保护通过。

## 方法

[脚本](../../tools/t30/netlink-r1.sh)对 ef296c95cae8872760d925a7d91e82e36ac37d0a 做临时 git archive，在副本中构建 [Rust 探针](../../tools/t30/netlink-r1.rs)。使用 sudo -n unshare --net 创建全新网络命名空间，验证与父进程命名空间不同，起始仅有 lo。创建两台 dummy 设备，全部路由注入和读取都在该空间，退出自动销毁。未写宿主机路由，未更改内核或策略。独立 ip 命令按目的读取 main，仅供实验断言。原始记录见 [netlink-r1.log](evidence/RS-T30/netlink-r1.log)。

执行 bash tools/t30/netlink-r1.sh。需要源码历史、Rust 工具链、iproute2、Python 3 与非交互 sudo。可在仓库根目录用 sha256sum -c docs/reports/evidence/RS-T30/R1-SHA256SUMS 校验。接口索引、命名空间编号及错误码可能因内核而异。实测 Linux 7.0.0-1017-oracle，aarch64。

操作来自 [route.rs](../../crates/platform/src/linux/route.rs)。除 08 在 existing() 完成后、提交原 Netlink 请求前插入确定性外部写者之外，未改变任何操作顺序。插入点仅对 race 命令启用，未改变请求字段、标志和内核 ACK。07、09、10 不需要插入点。没有将反例解释为现行 Forwarding 已在真实产品中使用盲目 Replace。

## 观察结果

所有案例使用 198.51.100.0/24。默认 main 表 254、协议 242、metric 4242，网关 192.0.2.2，输出 r1a。另一网关 203.0.113.2 走 r1b。

|编号|输入|实测|
|---|---|---|
|01|排他新增、重复新增、两次 Replace|首次成功，重复 Exists(17)。先改网关，再改网关和出口均成功|
|02|旧路径删除请求分别改变网关、出口、metric 或表号|四次均 NotFound(Some(3))。表号对照使用既有 local 255，main 原路径保持|
|03|精确删除后重复，再修改不存在路径|首次成功，重复删除 errno 3。Replace 在用户态预查返回 NotFound(None)，没有发送修改|
|04|不可达网关或不存在出口 999999|Add 与 Replace 均返回 errno 101，原有路径不变|
|05|协议 4、metric 5000 外部路径|可与 4242 共存，4242 的增删改未破坏 5000|
|06|相同 metric、不同协议、相同网关与出口|排他 Add 返回 errno 17。Replace 预查拒绝，精确 Delete 返回 errno 3，外部项保留|
|07|外部程序先建协议 242、metric 4242、不同网关|replace_route 接受并覆盖该外部项。预查只校验协议、唯一性及支持性，不证明创建者|
|08|通过预查后外部写者换入协议 4、相同 metric|原请求返回成功，外部项被协议 242 新路径覆盖|
|09|外部路径额外指定 src 192.0.2.1，其余字段相同|delete_route 的预查拒绝。无 Dump 的 delete_gateway_path 成功删除该外部路径|
|10|原路径被外部删除并按相同字段重建|精确 Delete 返回成功，重建的外部路径消失|

## 最小反例

08 的起点是本次探针成功 Add 的路径。existing() 校验成功后，第二个进程删除旧项并注入协议 4、metric 4242、网关 192.0.2.3。独立读取确认它确实存在。原 Replace 发送 NLM_F_REPLACE 并收到成功 ACK，随后仅剩协议 242 的新路径。请求中没有对旧协议和旧网关的原子比较条件。

10 甚至不需要并发。成功 Add 后，外部进程在两个 API 调用之间删除并重建等值路径。旧 FIB 对应的所有路径字段均与新对象一致，精确 Delete 仍会删除新对象。09 表明额外的首选源地址也不受当前删除消息约束。

[connection.rs](../../crates/platform/src/linux/connection.rs)在请求中加入 ACK 标志，按序列号接收内核结果。成功仅说明内核接受该操作。非零错误响应是明确拒绝，用户态预查失败没有写 ACK。超时、响应截断或连接中断不能由这组成功案例推断结果，未执行结果未知的生产恢复测试。

**裁决入口**见[最小安全前提](RS-T30-R1-architecture-decisions.md)。本轮没有修改生产代码或继续后续性能验收。
