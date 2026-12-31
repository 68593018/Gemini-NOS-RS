# Gemini-NOS-RS 产品构建及运行指南

M3 固定 Router 在 Linux ARM64 和 x86_64 上使用 stable、rustfmt、Clippy 和 Cargo.lock。测试需要 Python 3、iproute2、网络命名空间及非交互 sudo。产品和管理域选配见[版本清单](../reports/RS-T36-version.md)。先核对[容量](../reports/RS-T36-product-capability.md)和[部署限制](../reports/RS-T36-known-limitations.md)，特别是路由位置独占与 T31 V32。

## 构建与启动

从仓库根目录执行。以下命令假设专用测试网络命名空间 r1 已创建，并有 lan、link12 两个接口。启动前确认接口和 Startup 内容属于该实例。不要在宿主业务网络中直接套用示例。

```bash
cargo build --release --locked -p nos-router
cargo build --release --locked -p nos-management --features client --bin nos-cli
sudo install -d -m 0700 /run/gemini-nos /var/lib/gemini-nos
target/release/nos-router --help
target/release/nos-router --version
sudo ip netns exec r1 target/release/nos-router \
  --socket /run/gemini-nos/router.sock \
  --startup /var/lib/gemini-nos/startup.bin --enable-forwarding
```

示例中两条路径也是默认值。每个实例指定独立的文件路径和 Namespace，保证每个 Startup 只有一个写入者。使用可信父路径，直接上级目录需归运行用户所有，禁止组和其他用户访问，建议 0700。UDS 权限 0600。服务端需有效 CAP_NET_ADMIN、可读 /proc、Netlink 权限。显式开关仅在 IPv4 转发关闭时写入该 Namespace 的 sysctl，需允许写入，退出后保留。省略开关时要求已开启转发。创建 Namespace 及进入 Namespace 的权限另由部署者提供。

## 配置及恢复

另开终端，使用同一用户访问本地文件系统上的 UDS。下例主动移除 CLI 的网络管理能力。对端及回程路径需另行配置。

```bash
sudo setpriv --bounding-set=-net_admin target/release/nos-cli --socket /run/gemini-nos/router.sock <<'CLI'
show version
configure terminal
interface lan
no shutdown
ip address 192.168.1.1/24
exit
interface link12
no shutdown
ip address 10.0.12.1/30
exit
ip route 192.168.3.0/24 10.0.12.2
commit
show running-config
show system status
show interface
show ip route
show ip fib
show ip forwarding failures
save
show startup-config
CLI
```

Commit 后业务异步应用，可重复查询核实。[命令参考](cli-reference.md)说明事务冲突及回滚范围。Save 持久化当前 Running。未保存的提交、未提交的 Candidate 和回滚历史不会从文件恢复。缺文件时从版本 0 启动。已有文件使用 Config Center Format 2 封装，旧版请先[离线转换](config-center.md#rs-t27-路由产品)，勿用纯 JSON 替换。读取、校验或模型错误会保留原文件并报错，核对权限或换回经确认的备份。参数错误退出码 2，启动或任务错误为 1，正常退出为 0。

使用 Ctrl+C 或向日志中确认的产品 PID 发送 SIGTERM。等待有序停止后以相同参数重启。地址和链路设置可留在内核中。遇到旧 UDS，先核对进程、命名空间和路径归属，再由管理员隔离确认失效的文件。历史地址和路由需逐项核查，冲突可见于 Forwarding 查询。不得批量清空路由或盲删 Socket。

## 自动实验

需免交互 sudo、iproute2、iputils-ping、util-linux、Python 3.10+ 及支持 pidfd 的 Linux。以下三个命令各自创建并清理独立环境，失败时查看 target/verification/router-*.log。

```bash
./scripts/verify-router.sh functional
./scripts/verify-router.sh scale
./scripts/verify-router.sh stress
```

手工管理一套空实验环境时，先构建两个程序，使用不存在的目录。脚本只预配置两端 Host。产品程序路径固定为仓库 target/release 下的文件。

```bash
D=/run/router-experiment
sudo python3 -B scripts/nos_env.py create "$D"
sudo python3 -B scripts/nos_lab.py start "$D"
sudo python3 -B scripts/nos_lab.py status "$D"
sudo python3 -B scripts/nos_lab.py log "$D" r1
sudo target/release/nos-cli --socket "$D/r1.sock" -c 'show system status'
sudo python3 -B scripts/nos_lab.py stop "$D"
sudo python3 -B scripts/nos_env.py destroy "$D"
```

start、stop、status、log 可追加 r1、r2、r3，默认全部。文件按节点使用 .pid、.sock、.bin 和 .log 后缀。只重启时保持环境和目录。destroy 检查进程后删除命名空间，手工模式保留目录内的日志及配置，复测可选新目录。
