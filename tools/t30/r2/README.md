# RS-T30-R2 验证

在仓库根目录执行。需要完整历史、Rust、Python 3、iproute2 和可在临时 namespace 中运行的非交互 sudo。所有内核实验只操作临时网络。真实 ENOBUFS 实验暂停夹具自己拉起的路由器。正常发布构建无性能插桩。

```bash
source ~/.cargo/env
d=target/verification/r2-repeat
mkdir -p "$d"
src=tools/t30/r2
cargo build --locked --release -p nos-router --bin nos-router -p nos-management --features nos-management/client --bin nos-cli
bash "$src/ack.sh" >"$d/ack" 2>&1
bash "$src/netlink.sh" >"$d/direct" 2>&1
bash "$src/soak.sh" "$d"
bash "$src/net.sh" "$src/diff.py" >"$d/diff" 2>&1
bash "$src/net.sh" "$src/diff.py" "$d/diff" >"$d/replayed" 2>&1
bash "$src/net.sh" "$src/recovery.py" >"$d/recovery" 2>&1
bash "$src/net.sh" "$src/product.py" compare B 0 0 >"$d/compare" 2>&1
tar xzf docs/reports/evidence/RS-T29/baseline.tar.gz -C "$d" full-replay.log
OUT="$d" bash tools/t29/regression.sh >"$d/history" 2>&1
bash "$src/build.sh" >"$d/diag-build" 2>&1
# 本机复用已核验的 T29 B 二进制。新检出缺失时从同源构建。
if ! test -x target/t29/B/nos-router; then
    bash tools/t29/build.sh B 30f7e7b >"$d/A-origin" 2>&1
fi
bash "$src/perf.sh" "$d" >"$d/order" 2>&1
bash "$src/net.sh" "$src/queue_sample.py" >"$d/queue" 2>&1
python3 "$src/stats.py" "$d" "$d/csv"
```

perf.sh 在专用输出目录内按 done 续跑。新测量使用新目录。每档 trial 0 预热，1～5 正式。A 为增量 Route 加旧 Forwarding，B 为 R2，B-trace 是隔离的诊断副本。正式生产时间使用无探针二进制。老数据的验证入口仍为 tools/t30/stats.py 与 analyze.py。结果观察工具中 NEW 与 DEL 按 R1 夹具所用协议过滤，独立核对还会检查每个目的地址与下一跳。勿在生产命名空间使用本测试。

复算交付数据时先在 evidence/RS-T30/R2 目录校验 SHA256SUMS，解开 raw.tar.gz 到空目录，再把该目录及新输出目录传给 stats.py。最终 CI 只能在推送后生成，可运行 python3 tools/t23/ci.py 运行号 rs-t30 完整提交号。
