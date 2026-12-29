# RS-T17 M0～M2 生产回归

[版本及环境](RS-T17-verification.md) · [回归证据](evidence/RS-T17/regression/) · [命令与结果](evidence/RS-T17/regression/run.log)

本机 ARM64 在生产 Workspace 完成功能回归。Router 与 CLI 的 [SHA-256](evidence/RS-T17/regression/binaries.sha) 与 [RS-T16](evidence/RS-T16/binaries.sha) 完全相同。原型变更独立于生产包。双架构 RS-T17 CI 验证原型，生产回归的本轮执行范围为本机。

|领域|实测结果|
|---|---|
|基础构建与 Data Core|[verify.log](evidence/RS-T17/regression/verify.log) 覆盖格式、Clippy、构建、架构、特性、Data Core、配置、文档测试。Debug / Release 的默认和全特性四组各通过 102 项，单独文档测试通过 18 项|
|Linux、Interface、Route、Forwarding、Management|五套 functional 通过，Forwarding 和 Management 分析脚本通过。覆盖真实命名空间、地址与链路变化、候选路由、外部项保护、管理事务|
|Router|默认、1、2、4、auto 各执行 functional。启动、保存、回滚、重启、退出及清理通过|
|集成|[三路由器两主机](evidence/RS-T17/regression/topology.log) 在 current 与双 Worker 验证双向通信、换路及外部项保留。另执行 [network 2](evidence/RS-T17/regression/network.log)|
|负例|[安装故障](evidence/RS-T17/regression/install-fault.log) 两模式验证不可达下一跳拒绝、恢复与外部冲突|
|性能冒烟|[快速回归](evidence/RS-T17/regression/quick.log) 六套完成，927 条统计序列，退出断言失败 0。[原始日志和汇总](evidence/RS-T17/regression/quick/)|
|历史证据|重新验证 T15.1、T16 校验清单，并由 runtime_check.py 复算 T15.1 记录。没有重跑全部历史性能矩阵和 1800 秒长稳|

T16 的 CONDITIONAL READY 保持不变。真实内核删除拒绝仍为 NOT VERIFIED。异常退出后的资源所有权、换路空窗、大规模全量计算和锁竞争、CLI 尾延迟及高负载 UDP 丢包仍见[已知限制](RS-T16-known-limitations.md)。

## 复现命令

从仓库根目录执行。命名空间集成需要 Linux 网络管理权限和相应工具。

```bash
set -euo pipefail
out=$(mktemp -d)
scripts/verify.sh
for name in linux interface route forwarding management; do
  scripts/"$name"-test.sh functional 2>&1 | tee "$out/$name.log"
done
for name in forwarding management; do
  python3 scripts/check-"$name".py "$out/$name.log"
done
scripts/verify-router.sh functional
for mode in 1 2 4 auto; do
  sudo -n python3 -Bu -c 'import sys; sys.path.insert(0,"scripts"); import runtime_lab, verify_router; runtime_lab.configure(sys.argv.pop()); verify_router.main()' functional "$mode"
done
sudo -n python3 -Bu scripts/m2_accept.py
sudo -n python3 -Bu scripts/runtime_lab.py network 2
sudo -n python3 -Bu -c 'import sys; sys.path.insert(0,"scripts"); from runtime_lab import configure; from perf_lab import failure
for mode in ("current","2"):
    configure(mode)
    failure()'
scripts/verify-perf.sh --profile quick --only core,route,interface,product,management,config
python3 -B scripts/runtime_check.py docs/reports/evidence/RS-T15.1
for task in RS-T15.1 RS-T16; do
  (cd docs/reports/evidence/"$task" && sha256sum -c SHA256SUMS)
done
sha256sum -c docs/reports/evidence/RS-T17/regression/binaries.sha
```
