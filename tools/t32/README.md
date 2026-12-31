# RS-T32 复核

使用 Linux、原有隔离 netns 夹具、stable Rust、Python 3.11 以上及非交互 sudo。下面在仓库根目录执行。测试仅使用临时网络。A 是合入后的 main，B 为 rs-t32。路径中保留 nos-router 文件名供已有 pid 检查。

```bash
set -eo pipefail
source ~/.cargo/env
d=target/t32/raw
mkdir -p "$d/final" target/t32/{A,B}
old=$(mktemp -d)
git archive da47470 Cargo.toml Cargo.lock crates products tools | tar -xC "$old"
(cd "$old" && cargo build --release --locked -p nos-router)
cp "$old/target/release/nos-router" target/t32/A/
scripts/t27.sh build "$d/final"
cp target/release/nos-router target/t32/B/
scripts/t27.sh check "$d/final"
scripts/t27.sh regression "$d"
bash tools/t32/boundary.sh >"$d/boundary"
python3 tools/t32/examples.py >"$d/final/examples" 2>&1
cargo test -p nos-cli-spec --locked >"$d/final/units" 2>&1
bash tools/t30/r2/net.sh tools/t32/compat.py >"$d/final/compat" 2>&1
OUT="$d/final" bash tools/t32/regress.sh >"$d/final/additional" 2>&1
sed 's@target/r2/nos-router@target/t32/B/nos-router@' tools/t30/r2/diff.py >target/t32/forward.py
bash tools/t30/r2/net.sh target/t32/forward.py >"$d/final/diff-fwd" 2>&1
bash tools/t30/r2/ack.sh >"$d/final/ack" 2>&1
OUT="$d/final" bash tools/t32/soak.sh
python3 tools/t32/trace.py >"$d/trace-build" 2>&1
bash tools/t32/measure.sh
```

trace.py 只给临时 git archive 副本插桩，不修改仓库或 A、B 正常构建。工具复用 tools/t28/lab.py、tools/t29/network.py、tools/t30/r2 与 tools/t31 的生产装配检查。静态路由在 r1 上准备，两版轮换读取同一份 Startup。性能阶段应避开编译与长稳。

离线复核使用下列命令。

```bash
e=docs/reports/evidence/RS-T32
(cd "$e" && sha256sum -c SHA256SUMS)
tmp=$(mktemp -d)
tar -xzf "$e/raw.tar.gz" -C "$tmp"
python3 tools/t32/stats.py "$tmp/raw" | cmp - "$e/performance.csv"
python3 -B tools/t29/stability.py "$tmp/raw/final" | cmp - "$tmp/raw/final/stability.md"
```

追加 10K 长批复测及完整离线检查。

```bash
bash tools/t30/r2/net.sh tools/t32/repeat.py >"$d/repeat" 2>&1
python3 tools/t32/repeat.py "$d/repeat" >"$d/repeat-summary"
python3 tools/t32/check.py "$tmp/raw"
```
