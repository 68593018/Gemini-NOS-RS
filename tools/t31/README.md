# RS-T31 复核

在仓库根目录执行。Linux 测试复用 scripts、tools/t28、tools/t29、tools/t30 的隔离命名空间、产品装配与 UDS 夹具。需要 sudo、iproute2、strace、stable Rust 和 Python 3。原始归档校验与复算使用 `python3 -B tools/t31/verify.py`。

1. A 从 53344841 的隔离工作树构建。复制本分支 tools/interface-check.rs 和 tools/t31 到该树，运行 `bash tools/t31/build.sh A`，把 target/t31/A 复制回测试树。B 在本分支运行 `bash tools/t31/build.sh B`。另按 scripts/t27.sh build 构建 nos-cli。建立 target/t31/raw。
2. `scripts/linux-test.sh functional`、`scripts/interface-test.sh functional`、`bash tools/t31/unknown.sh` 和 `bash tools/t31/regress.sh` 做功能与历史验证。日志输出重定向到 raw，regress.sh 自行建立 regression。历史脚本含真实网络测试与产品选配。
3. `bash tools/t30/r2/net.sh tools/t31/diff.py` 保存为 raw/diff。追加参数 target/t31/raw/diff 重放。相同入口运行 association.py 和 replacement.py A、B。replacement.py 保留正确性断言，当前应非零退出。
4. `OUT=target/t31/raw/final bash tools/t31/network.sh soak`。原始两份日志和复核结果保存在 final/。
5. `bash tools/t31/perf.sh`、`bash tools/t31/network.sh product` 测真实 A/B。memory.sh 需历史 tools/t29/build.sh 和 tools/t30/r2/build.sh 生成的 B-scale、memory/tests，本次二进制哈希与历史归档一致。repeat.sh 只在已有首轮输出时执行一次，将并行负载的数据放入 loaded/，随后独立重测。
6. `bash tools/t31/diagnostic.sh B A` 只在临时 git archive 中添加时钟，随后 `bash tools/t31/stages.sh`。冷启用 `bash tools/t30/r2/net.sh tools/t31/product.py cold B-trace 10000 20` 保存到 raw/cold。另执行 `bash tools/t31/delta.sh` 独立度量决策。隔离插桩不会进入产品。
7. `python3 tools/t31/stats.py target/t31/raw target/t31` 生成两份 CSV。另运行 delta.sh 的采样循环重测已生成的两个 delta 程序。原始数据第 0 轮保留且不计入正式统计，分位数取最近秩。
