# RS-T10 验收矩阵

基线 [50674bc](https://github.com/68593018/Gemini-NOS-RS/commit/50674bc38f00344151922430418d6f5df549e2b3) 对应 [CI 52415007403](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52415007403)。本地、origin/main 和远端相同。实现提交 [19fa722](https://github.com/68593018/Gemini-NOS-RS/commit/19fa72237ed16380afec4ae91ebe33009bc63cf0) 对应 [CI 52417374458](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52417374458)。最终归档提交独立复核，避免提交内嵌自身哈希。

## 复现

```bash
./scripts/verify.sh
./scripts/linux-test.sh functional
./scripts/interface-test.sh functional
./scripts/interface-test.sh stress
python3 scripts/check-interface.py
# 最终提交推送后，传入对应成功的 GitHub Actions Run ID
python3 scripts/check-interface.py "$RUN_ID"
```

需要 Linux、sudo -n、iproute2、ping、timeout。宿主创建两个唯一命名空间，在其中创建 Veth 和配置对端。ip netns exec 进入目标空间后测试程序校验网络空间标识，创建 Runtime、Manager 和连接。只由 Config Center 驱动 NOS 侧业务地址。外部 ip 注入和独立核对在测试程序及脚本内执行。创建空间需要相应挂载及管理权限，网络修改需要 CAP_NET_ADMIN。无权限直接失败。超时或退出由 EXIT 清理。

[原基线](evidence/RS-T10/baseline.log) · [工程回归](evidence/RS-T10/regression.log) · [T9 真实内核回归](evidence/RS-T10/linux.log) · [Interface 功能日志](evidence/RS-T10/functional.log) · [长时负载](evidence/RS-T10/stress.log) · [双架构原始作业](evidence/RS-T10/ci.json)

|编号|结果|自动化判据|
|---|---|---|
|V1|PASS|Debug/Release 逐名保留默认 79、全特性 84 项|
|V2|PASS|模型单测校验名称、MTU、IP、重复和长度边界|
|V3|PASS|InterfaceTable 配对读写句柄，独立 Admin/Oper 映射|
|V4|PASS|Workspace 方向、Network 不直连 Netlink、默认裁剪|
|V5|PASS|注入打开失败返回错误，无 Ready。正常打开完成发现|
|V6|PASS|初始化发现 lo、Veth 及带地址的 race 接口|
|V7|PASS|暂停首次 Dump，外部增删、修改 MTU、增加地址后收敛。初始真实溢出返回错误|
|V8|PASS|提交 Down、回滚 Up，查询实际状态|
|V9|PASS|MTU 1410、1500 等变更和独立 ip 检查|
|V10|PASS|空地址起步，提交后出现 192.0.2.1/24|
|V11|PASS|回滚后第二地址消失，ip 核实|
|V12|PASS|同接口两个不同 IPv4 地址|
|V13|PASS|丢弃 Candidate 和非法提交均不改变版本|
|V14|PASS|不存在接口保留 Running，Failed，无伪造表行|
|V15|PASS|MTU 1440 成功、删除被保护，保留两个实际地址和失败原因|
|V16|PASS|相同提交不增加写计数及表更新|
|V17|PASS|同线程连续提交 100 个版本合并成一次 MTU 写入|
|V18|PASS|回滚产生新版本，重新确认管理状态、MTU 和地址|
|V19|PASS|保存、重新加载 Startup 后修复外部 MTU 变化|
|V20|PASS|外部 Down 和 MTU 变化可见，Failed 且无抢占写入|
|V21|PASS|外部地址增删更新集合|
|V22|PASS|dummy 创建、删除和订阅通知|
|V23|PASS|race 改名，删除后显式复用索引 77，新接口无旧地址|
|V24|PASS|借用预存地址后撤销配置保留，重启后不猜测所有权|
|V25|PASS|主地址删除时保护外部次地址|
|V26|PASS|单测重复事件仅首次发布，真实快速往返变更无冗余行更新|
|V27|PASS|实际阻塞消费并注入 2048 次 MTU 变更，ENOBUFS、Lost、撤回、重新订阅、重建和读者通知|
|V28|PASS|受控取消 Manager，真实内核已修改且未确认，新实例读回 MTU 1477，无重复写|
|V29|PASS|初始 resync、按键 Changes、删除后重读|
|V30|PASS|两个独立订阅者，容量 1 的读者溢出并恢复后与 Query 全量一致|
|V31|PASS|all、get、report 查询实际属性、版本、应用与同步状态|
|V32|PASS|业务地址 ping 对端 2/2，0% 丢包|
|V33|PASS|50 次启停，停止后新提交不下发，FD 和 Task 恢复|
|V34|PASS|300 秒配置与外部事件混合负载，资源及分位数见稳定性报告|
|V35|PASS|aarch64 本机与 ubuntu-24.04-arm 原生 Namespace|
|V36|PASS|ubuntu-24.04 x86_64 原生 Namespace|
|V37|PASS|格式、默认与全特性 Check、严格 Clippy、Debug/Release、文档、Router|
|V38|PASS|文档、路线和变更范围脚本检查，人工复核无越界业务|
|V39|PASS（实现提交）|最终归档提交的 SHA、远端一致性、干净工作区和双架构作业见最终核验附件|

真实内核测试与控制手段分开记录。打开失败由函数注入，重复同一事件为 Rust 单测，取消用受控 Future 调度，内核写和回读真实执行。未强制造成请求超时。没有启动 Route 或产品集成。
