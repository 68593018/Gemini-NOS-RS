# RS-T35 复验

在独立 Linux 测试机的仓库根目录运行。需要 Rust stable、Python 3、iproute2、历史 Git 对象和非交互 sudo。所有网络操作使用 T14 临时命名空间。请使用新的输出目录环境，尤其是 P5 的直方图以追加方式打开。生产版本固定为 73e5bf5，A 为 e97b8b8，C 重用 A。此次从 T34 保存的 A/B 直接复制并与已归档散列逐项比对，见 raw/verified-binaries。重新构建可执行下列命令。

```bash
set -euo pipefail
source ~/.cargo/env
mkdir -p target/t35/{A,B,raw}
for side in A B; do
    rev=73e5bf5
    if [[ $side == A ]];then rev=e97b8b8;fi
    work=$(mktemp -d)
    git archive "$rev" Cargo.toml Cargo.lock crates products tools | tar -xC "$work"
    (cd "$work" && cargo build --release --locked -p nos-router)
    cp "$work/target/release/nos-router" target/t35/"$side"/
done
cargo build --locked --release -p nos-management --features client --bin nos-cli
for side in A B;do cp target/release/nos-cli target/t35/"$side"/;done
d=target/t35/raw
{ git rev-parse HEAD; uname -a; cat /etc/os-release; lscpu; free -k; rustc -Vv; cargo -V; sha256sum target/t35/{A,B}/nos*; } >"$d/environment"
bash tools/t35/build.sh >"$d/probes" 2>&1
bash tools/t35/parse.sh >"$d/parse-build" 2>&1
bash tools/t35/recovery.sh >"$d/enobufs" 2>&1
bash tools/t35/regress.sh >"$d/regress" 2>&1
bash tools/t35/run.sh soak
bash tools/t35/run.sh linux
bash tools/t35/run.sh memory
```

长稳两模式并行，实测期间与历史回归及试跑共享 CPU。正式性能轮串行执行，使用固定副本，不从历史回归产生的不同 feature 产物取性能数。工具只在临时 git archive 中添加测试计时。P5 为历史 bench-metrics。其他内存测量用普通 Release。单轮原始时间戳、主机负载见 order，长稳和 Linux 各记录的 at 为 Unix 秒。性能轮 0 预热，1 至 5 统计。功能、故障、50 次启停及 1800 秒耐久窗口单独计数。pilot 为脚本校验，不进分位。

## 验证与重算

```bash
set -euo pipefail
ev=docs/reports/evidence/RS-T35
(cd "$ev" && sha256sum -c SHA256SUMS)
tmp=$(mktemp -d)
tar xzf "$ev/raw.tar.gz" -C "$tmp"
(cd "$tmp" && sha256sum -c raw.sha256)
python3 -B tools/t35/stats.py "$tmp/raw" memory linux >"$tmp/metrics.csv"
python3 -B tools/t35/extra.py "$tmp/raw" >"$tmp/extra.csv"
python3 -B tools/t35/raw.py "$tmp/raw" >"$tmp/linux.csv"
cmp "$tmp/linux.csv" "$tmp/raw/linux.csv"
python3 -B tools/t35/tables.py "$tmp/metrics.csv" >"$tmp/tables.md"
python3 -B tools/t35/stats.py "$tmp/raw" soak >"$tmp/stability.txt"
for f in metrics.csv extra.csv stability.txt; do cmp "$ev/$f" "$tmp/$f";done
```

CSV 每行有单位。P50 为中位数，P95、P99、P99.9 取最近秩。P99.9 仅 n≥1000 输出。n=5 时高分位均为最大值，不能推定极端概率。不同轮的同口径操作合并，不剔除调度离群点。吞吐按每轮单独计算。core 的 rate 为计时区间内调用数除以累计计时时间，不含循环外样本整理；P5 用历史整体墙钟吞吐。独立测得的各阶段分位不能相加。

- raw/linux 文件名给出场景、版本和数量。idle、route、runtime 表示静态条数，ports 是额外配置的 dummy 数。boot 的 after 为稳定窗口末，hwm 是到采样时为止的进程 VmHWM。CPU 以单核 100% 表示。worker_cores 是测量窗中累计 Worker 调度时间与墙钟比，短窗有边界误差。
- route 中 edit_check 包含预备编辑、逐行 UDS、提交、轮询、iproute2 与复核。commit、rib、fib、confirmed 都从发送 commit 计时。T28 对接口编辑取接口版本与直连前缀状态。admin/link 则独立查 oper、目标 RIB、FIB 和版本及 owned 数，link 从对端 ip 命令前开始。整批变更后再枚举协议 242 的所有目的与网关。
- T 为 T30 和 T33 诊断。阶段时间戳使用同一机器的 SystemTime，可能跨线程交错。refresh 表示订阅刷新完成，issued 为调用 RIB apply_batch 前，sensed 是增量通知分支，溢出走重扫时可能缺失。ack 是各 op.send 调用的累计墙钟，含编码、发送、调度与应答。guard 是获得锁后至释放前，format 是页处理减读取，可能含其他开销。
- runtime 的 rows 顺序为首帧、整次、服务端 query、execute、帧数和静态行数。四会话 mix 为 RIB/FIB 各二。solo 与 P6 都用 T33 版本轮询。P6 的 kernel 专项结果在 aba，A/B/C 每种 5×10 次新增。diagnostic 为独立 T 复测。sched_wait 是整个窗口所有存活线程排队时间差，不能按请求归因。peaks 的 10 ms 采样独立执行，不作为延迟数据。
- raw/memory 的 core 是 T28 行模型和公开 API，index 是原 storage28，hist 和 p5 为原 T8 入口，route 为 T29 Manager 加一次 statics 复制测量。静态路由规模不含直连。
- 最终 CI 使用 `bash tools/t35/ci.sh rs-t35` 核对两项原生作业及分支 SHA。最终归档不能自包含其提交散列，按 GitHub Verify 对应 head_sha 核对。
