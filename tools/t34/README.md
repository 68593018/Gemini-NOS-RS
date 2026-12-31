# RS-T34 复验

在 Linux 仓库根目录运行，要求 stable、iproute2、Python 3、sudo -n、独立网络命名空间及历史 Git 对象。A 为合入后 main，B 为当前实现。使用同一主机、工具链和 Release 参数。客户端代码未改，两个服务端共用相同的客户端。

```bash
set -euo pipefail
source ~/.cargo/env
mkdir -p target/t34/{A,B,raw}
d=target/t34/raw
tmp=$(mktemp -d)
git archive e97b8b8 Cargo.toml Cargo.lock crates products tools | tar -xC "$tmp"
(cd "$tmp" && cargo build --locked --release -p nos-router)
cp "$tmp/target/release/nos-router" target/t34/A/
cargo build --locked --release -p nos-router
cp target/release/nos-router target/t34/B/
cargo build --locked --release -p nos-management --features client --bin nos-cli
for side in A B; do cp target/release/nos-cli target/t34/$side/; done
sha256sum target/t34/{A,B}/nos* >"$d/binaries"
python3 tools/t34/audit.py >"$d/audit"
cargo test --locked -p nos-router --test assembly34 >"$d/assembly" 2>&1
python3 tools/t34/edges.py >"$d/edges" 2>&1
bash tools/t34/features.sh >"$d/features" 2>&1
for step in build check regression; do bash scripts/t27.sh "$step" "$d"; done
for name in regress.sh soak.sh client.py; do
    sed 's@target/t33@target/t34@g' tools/t33/$name >target/t34/run-$name
done
python3 -B target/t34/run-client.py >"$d/client" 2>&1
bash target/t34/run-regress.sh >"$d/extra.log" 2>&1
bash tools/t30/r2/net.sh target/t34/forward.py "$d/extra/diff-fwd" >"$d/extra/replay-fwd" 2>&1
bash tools/t30/r2/net.sh tools/t34/paired.py pause >"$d/pause" 2>&1
bash target/t34/run-soak.sh
# 等所有其他负载结束
bash tools/t30/r2/net.sh tools/t34/paired.py >"$d/perf" 2>&1
python3 tools/t34/stats.py "$d/perf" >"$d/metrics.md" 2>"$d/rounds"
```

run-regress.sh 会生成 target/t34/regress.sh，不能同名。历史入口会重编译工作区，严禁用期间变化的 target/release 替换已保留的 A/B。T33 用 tag 判断协议分帧，本次两边均使用 B 协议，按 side 区分版本。trial 0 为预热，1 至 5 为正式轮。P6 是四会话全读期间的写，delete、add、modify 是独立写。统计单位为 ms，idle 为单核百分比，Rss、Pss 为 KiB。启动耗时来自进程内时钟。原始日志中的 pilot 为高负载下脚本自检，不参与统计。

```bash
ev=docs/reports/evidence/RS-T34
(cd "$ev" && sha256sum -c SHA256SUMS)
scratch=$(mktemp -d)
tar -xzf "$ev/raw.tar.gz" -C "$scratch"
python3 tools/t34/stats.py "$scratch/raw/perf" >"$scratch/table" 2>"$scratch/rounds"
cmp "$scratch/table" "$scratch/raw/metrics.md"
cmp "$scratch/rounds" "$scratch/raw/rounds"
```

首组出现波动后按相同配置补跑两组。将上述 paired.py 的输出分别保存为 perf2、perf3，保留各自预热轮。合并复算执行以下命令。

```bash
python3 tools/t34/stats.py "$scratch/raw"/perf{,2,3} >"$scratch/combined" 2>"$scratch/all-rounds"
cmp "$scratch/combined" "$scratch/raw/combined.md"
cmp "$scratch/all-rounds" "$scratch/raw/combined-rounds"
```

并发新增诊断保持 T33 的 mutations 和轮询间隔。A 与 C 加载同一个基线文件，B 加载实现，三种顺序轮换。该组只用于定位，不混入正式配对。

```bash
bash tools/t30/r2/net.sh tools/t34/polls.py >"$d/polls" 2>&1
python3 tools/t34/inspect_polls.py "$d/polls" >"$d/poll-stats"
```
