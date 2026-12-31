# RS-T33 复测

在仓库根目录运行。需要 Rust、已缓存的锁文件依赖、Python 3、Linux iproute2、sudo -n 及独立 netns。与既有 Linux 回归使用相同权限。性能组单独顺序执行，保留足够内存。所有百万行样本仅在内存进程内。

```bash
source ~/.cargo/env
mkdir -p target/t33/{A,B,raw}
base=e11e651ec8e7b213869846d32796c2a835fda515
tmp=$(mktemp -d)
git archive "$base" Cargo.toml Cargo.lock crates products tools | tar -xC "$tmp"
build_pair_member() {
  cargo build --locked --release -p nos-router -p nos-management --features nos-management/client --bin nos-cli --bin nos-router
}
(cd "$tmp" && build_pair_member)
cp "$tmp"/target/release/nos-{router,cli} target/t33/A/
bash tools/t30/r2/net.sh tools/t33/baseline.py >target/t33/raw/baseline
build_pair_member
cp target/release/nos-{router,cli} target/t33/B/
cargo test --locked -p nos-router --test pages33
cargo test --locked -p nos-route -p nos-forwarding --all-features --lib continuation_checks
cargo test --locked -p nos-management --all-features --lib
python3 -B tools/t33/client.py
bash tools/t30/r2/net.sh tools/t33/perf.py pause
for step in build check regression; do scripts/t27.sh "$step" target/t33/raw; done
bash tools/t33/regress.sh
bash tools/t33/soak.sh
python3 -B tools/t33/trace.py
bash tools/t33/measure.sh
```

trace.py 仅修改临时归档。AT 和 BT 在读锁取得后启动时钟，遍历完毕即停止，释放锁后记录到线程局部值，在同一同步读取路径取出。SEND33 包括序列化和写等待。生产 A、B 无这些探针。memory33 在 BT 的相同实现上对比旧 all 的无界 range 路径和业务 page。size=0 专指基线算法，业务 API 拒绝 0。每个规模、表、轮次和大小单独进程。只在 10K、100K 追加四读一写竞争。

perf、trace 每行 DATA 后为 JSON。rows 各列依次为首完整帧、总耗时、业务读取、服务端执行、帧数、静态路由数。readers 的每个二元组分别为成功与已收到部分数据后以业务不可用终止的次数。P6/P7 的 visible 是从发送 commit 到观测到目标配置版本、匹配的 RIB 版本和目标 owned 数量。P12 和修改另走 T28 的内核核对路径。memory.csv 是分段记录，case 后为表、规模、轮次、页大小，page 后为读取和锁时长。时间单位 ns，驻留内存 KiB，cpu 为单核百分比，rate 为请求每秒。预热轮 trial=0 保留在原始日志中。

```bash
ev=docs/reports/evidence/RS-T33
(cd "$ev" && sha256sum -c SHA256SUMS)
scratch=$(mktemp -d)
tar -xzf "$ev/raw.tar.gz" -C "$scratch"
python3 -B tools/t33/stats.py "$scratch/raw" "$scratch"
for name in linux memory rounds; do cmp "$scratch/$name.csv" "$ev/$name.csv"; done
```
