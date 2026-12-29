# RS-T16 M2 验收矩阵

[基线](evidence/RS-T16/baseline.log) · [命令与退出结果](evidence/RS-T16/run.log) · [原始数据](evidence/RS-T16/) · [校验清单](evidence/RS-T16/SHA256SUMS)

本地为 Linux ARM64、Rust 1.101.0、锁定依赖。下表的 PASS 仅针对本项范围。历史未验证项继续单列在[限制清单](RS-T16-known-limitations.md)。新增场景在历史回归之外执行，原判据保留。

|编号|状态|核对内容与证据|
|---|---|---|
|V1|PASS|main 本地及远端均为 03260dbc42f26794683c5327119b06af28661414。[指定 CI 52478468815](evidence/RS-T16/ci-52478468815.json) 对应相同提交，两项成功|
|V2|PASS|[六成员、依赖、许可证、代码量与安全](RS-T16-architecture-baseline.md)，[选配](evidence/RS-T16/features.log)|
|V3|PASS|[verify.log](evidence/RS-T16/verify.log) 的 fmt、check、Clippy、构建、版本、文档、测试及架构检查|
|V4|PASS|同一日志覆盖类型编译反例、写权、读者、批次、订阅、毒化和重同步|
|V5|PASS|版本冲突、校验、回滚、并发保存、损坏拒绝及目录同步不确定性，另见[产品](evidence/RS-T16/router.log)|
|V6|PASS|[Linux Access](evidence/RS-T16/linux.log) 真实命名空间、地址、链路、路由和清理|
|V7|PASS|[Interface](evidence/RS-T16/interface.log) 配置应用、状态回读、漂移和丢失恢复|
|V8|PASS|[Route](evidence/RS-T16/route.log) 直连、静态、候选、配置与接口变化|
|V9|PASS|[Forwarding](evidence/RS-T16/forwarding.log) 核对及[分析](evidence/RS-T16/check-forwarding.log)，[真实安装拒绝与恢复](evidence/RS-T16/install-fault.log)。撤回拒绝另列|
|V10|PASS|[Management](evidence/RS-T16/management.log) 与[判定](evidence/RS-T16/check-management.log)，16 会话上限、并发冲突、协议错误和超时|
|V11|PASS|[正式产品](evidence/RS-T16/router.log) 参数、装配、监听、故障输入、启动与清理|
|V12|PASS|[三路由器、两主机](evidence/RS-T16/topology.log)，初始 RIB、FIB、内核 main 逐项一致，3 / 4 / 3 项|
|V13|PASS|同一拓扑逐方向 Ping、65536 字节 TCP、1024 字节 UDP 往返内容核验，另有[短时 iperf3](evidence/RS-T16/network.log)|
|V14|PASS|Router functional 检查链路关闭与恢复、路由增删和通断。新增脚本检查同事务换下一跳、删除、保存路径恢复及外部所有权|
|V15|PASS|Save 只持久化 Running，未保存变更在重启后消失，三实例不重放 CLI，逐项核对原 Running 与业务|
|V16|PASS|默认模式及 MultiThread [1](evidence/RS-T16/router-1.log)、[2](evidence/RS-T16/router-2.log)、[4](evidence/RS-T16/router-4.log)、[auto](evidence/RS-T16/router-auto.log) 均执行完整 functional|
|V17|PASS|每拓扑三进程独立命名空间、UDS、Startup 和路由集合，分别停启并核对。另见 [T15.1 多实例](RS-T15.1-performance-report.md)|
|V18|PASS|[积压恢复](evidence/RS-T16/network.log) 四轮，Route 日志有真实 ENOBUFS，Forwarding 隔离测试观察到订阅溢出和重新绑定|
|V19|PASS|正常退出清理、UDS 消失、受管静态路由清空、外部项保留。另复算 [500 次启停](evidence/RS-T16/previous.log)。SIGKILL 残留是独立负例|
|V20|PASS|双架构 [T16 自动化 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52480049168)，[步骤记录](evidence/RS-T16/ci-52480049168.json)，归档提交按下述方式追溯|
|V21|PASS|[性能基线](RS-T16-performance-baseline.md) 按版本、负载与取样边界归档 T6～T8、T10～T15.1|
|V22|PASS|[历史校验](evidence/RS-T16/t15.1-integrity.log)、[复算](evidence/RS-T16/previous.log) 和 [Release 摘要](evidence/RS-T16/binaries.sha)，保留四轮长稳的不同运行条件|
|V23|PASS|[RS-ADJ-21～27](RS-T16-architecture-decisions.md) 明确区分裁决、当前能力与待审事项，保留真实内核删除失败缺口|
|V24|PASS|[路线图](../development/roadmap.md) 保留正式编号和盒式优先策略，后续任务包待审|
|V25|PASS|[汇总及交付索引](RS-T16-summary.md)，报告、脚本、依赖、原始日志与双架构证据|

### 回归计数说明

默认 / 全特性分别执行 Debug 和 Release。每组合均 102 项通过，历史默认 79 项、全特性 99 项逐名保留，不能将相同测试跨组合相加当作独立用例。常规测试中标记 ignored 的 kernel_lifecycle 在独立 namespace 运行并通过。single_writer_four_readers 为显式性能用例，复用 [T15.1 的 25 个进程](evidence/RS-T15.1/data.log)。未重复执行性能矩阵或长稳。

### 转发闭环与故障边界

```text
A 192.168.1.10/24 -- R1 -- 10.0.12.0/30 -- R2 -- 10.0.23.0/30 -- R3 -- B 192.168.3.10/24
                         + 10.0.42.0/30
```

[环境脚本](../../scripts/nos_env.py) 只建立命名空间、veth 和主机端地址与缺省路由。产品负责启用转发。初始空配置检查后，经无 CAP_NET_ADMIN 的正式 nos-cli 提交三台路由器的接口、IPv4 和静态路由，逐条核对网关、输出接口、protocol 与 metric。

[新增检查](../../scripts/m2_accept.py) 在 current 和双 Worker 各做一轮。通过 CLI 在 R1、R2 原链路增加第二个直连网段，在一个 Candidate 内将 R1 至 192.168.3.0/24 的网关从 10.0.12.2 改为 10.0.42.2。核验新路径后保存，再删除但不保存，确认 RIB、FIB、内核三处均消失。重启后逐台比对配置并确认新路径。初始、换路后、重启后三阶段各检查双向业务，合计 12 次 TCP 和 12 次 UDP 内容校验。

外部写入仅用于故障注入。用非业务前缀 198.51.100.0/24、metric 18 模拟外部路由，NOS 同前缀申请报告 Conflict，不计入确认 FIB，退出后原项保持。另在独立故障拓扑暂时移除直连以触发 Kernel(NetworkUnreachable, 101)，恢复后确认安装。上述注入均不提供受测主机间的转发路径。Ready 可以与逐项失败并存。

### 复跑及归档

需要 Rust stable、Linux iproute2、ping、iperf3 和可创建临时网络命名空间的 sudo。仓库根目录执行，使用独立输出目录，避免覆盖原始证据。

```bash
set -euo pipefail
source "$HOME/.cargo/env"
out=$(mktemp -d)
scripts/verify.sh
for name in linux interface route forwarding management; do
  scripts/"$name"-test.sh functional 2>&1 | tee "$out/$name.log"
done
for name in forwarding management; do
  python3 scripts/check-"$name".py "$out/$name.log"
done
scripts/verify-router.sh functional
for m in 1 2 4 auto; do
  sudo -n python3 -Bu -c 'import sys; sys.path.insert(0,"scripts"); import runtime_lab, verify_router; runtime_lab.configure(sys.argv.pop()); verify_router.main()' functional "$m"
done
sudo -n python3 -Bu scripts/m2_accept.py
sudo -n python3 -Bu scripts/runtime_lab.py network 2
sudo -n python3 -Bu -c 'import sys; sys.path.insert(0,"scripts"); from runtime_lab import configure; from perf_lab import failure
for mode in ("current","2"):
    configure(mode)
    failure()'
python3 -B scripts/m2_inventory.py "$out"
python3 -B scripts/runtime_check.py docs/reports/evidence/RS-T15.1
(cd docs/reports/evidence/RS-T15.1 && sha256sum -c SHA256SUMS)
(cd docs/reports/evidence/RS-T16 && sha256sum -c SHA256SUMS)
```

inventory 需要完整基线 Git 对象，检查自基线以来 Rust 目录与清单是否未变。后续开发应在本次归档提交复跑。最终 CI 由推送触发，两个 runner 的 verification-* 工件保留 revision.log、m2-topology.log 和历史验证日志。revision.log 绑定实际 SHA、架构、运行链接与二进制摘要。最终运行号随交付回执给出。
