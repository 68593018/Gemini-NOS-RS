# RS-T36 最终功能回归

在合入后 4144e1c 原生 ARM64 工作树运行，生产、依赖与构建输入和送审树一致。复用 [T35 回归入口](../../tools/t35/regress.sh) 仅替换工作目录与 B 文件取法。A 为本地保留的 T33 e97b8b8，B 为本次 t27 build 及历史入口后的 Release，散列见 raw/binaries。比较不含 V33 性能。两个脚本退出码均 0。[日志包](evidence/RS-T36/regression.tar.gz) 内 raw/ 相对路径如下。

|入口|结果|复核位置|
|---|---|---|
|scripts/t27.sh build/check|配置转换、历史、保存、恢复与产品校验通过|host、conversion.log、public.log、product.log、shutdown.log|
|t27 regression → t22 → t19-regression|21/21，含 Linux、接口、路由、转发、管理、Router、T18 Startup 与归档|history/results 及同名日志|
|verify.sh|fmt、Clippy -D warnings、默认和全特性 Debug/Release Workspace Tests、doc 通过|history/verify.log|
|t18-build.py、t34/features.sh|16 棵构建树、8 管理组合，非法特性拒绝|history/trees、features|
|assembly34、edges.py|上游启动失败时下游等待和停止，错配编译反例|assembly、edges|
|t32/compat.py|A/B 各 39 输入，A 保存后 B 恢复|extra/compat|
|T31 diff、T29 incremental_replay、T30 R2 diff/ack|接口 500 批与回放、Route 512 批、Forwarding 1000 批与回放、拒绝及丢 ACK 通过|extra/replay-if、replay、replay-fwd、ack（均在 extra 下）|
|prefix28、pages33、Patricia|五项前缀测试、翻页及边界、含 ignored 的树测试通过|extra/prefix、history/verify.log、history/nodes.log|
|t33/client.py、perf.py pause|终帧、错误、EOF、错 id、断管和超时。10K FIB 停读时另一连接可查改，FD 14→15→14，续帧期间可停机|client、pause|
|m2_accept、runtime_lab smoke|三路由器两主机双向 Ping、TCP 65536 B、UDP 1024 B，外部路由保留，命名空间清理。current/1/2/4/auto 全过|history/topology.log、history/runtime-*.log|

长稳和 100 次启停仅引 [T35 原档](RS-T35-stability-report.md)。未重新执行性能矩阵。最终原生 Verify 按[版本清单](RS-T36-version.md)的 SHA 绑定，远端工作流与本地补测范围分别记录。

## 复核

```bash
set -euo pipefail
cd docs/reports/evidence/RS-T36
sha256sum -c SHA256SUMS
d=$(mktemp -d)
tar -xzf regression.tar.gz -C "$d"
(cd "$d/raw" && sha256sum -c -) <raw.sha256
```

在独立 Linux 测试仓库复跑需先按 [T35 构建步骤](../../tools/t35/README.md)准备 A 和 CLI，使用隔离 netns 与非交互 sudo。以下仅跑功能。

```bash
set -euo pipefail
mkdir -p target/t36/{A,B,raw}
cp target/t35/A/nos-* target/t36/A/
sed -e 's/t35/t36/g' -e '/^for name/i cp target/release/nos-{router,cli} target/t36/B/' tools/t35/regress.sh >target/t36/run.sh
bash -x target/t36/run.sh
sed s@target/t33@target/t36@g tools/t33/perf.py >target/t36/pause.py
bash tools/t30/r2/net.sh target/t36/pause.py pause
```
