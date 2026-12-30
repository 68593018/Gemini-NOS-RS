# RS-T21 · V1–V55

[证据目录](evidence/RS-T21/) · [自动审计](evidence/RS-T21/audit.log) · [历史回归](evidence/RS-T21/results) · [专项原始日志](evidence/RS-T21/nodes-new.log) · [计时原始数据](evidence/RS-T21/raw.csv)

以下路径相对证据目录。C 表示 nodes-new.log 及 tools/t21/check.rs，R 表示 verify.log 和 compile.log，P 表示 raw.csv 和 median.csv。最终归档提交的 SHA 与运行号以交付消息和 GitHub 同 SHA 的检查为准，归档内 CI JSON 记录代码提交。

| 编号 | 验收 | 结果 | 证据 |
|---|---|---|---|
| V1 | 快进及基线 | PASS | baseline.log、52637960674.json、52642223840.json |
| V2 | 通用存储 | PASS | C 双宽度实例 |
| V3 | 共用算法 | PASS | C differential_v4/v6 |
| V4 | 原契约 | PASS | audit.log、key.rs |
| V5 | 规范化 | PASS | C all_lengths_and_compression |
| V6 | 压缩 | PASS | C inspect |
| V7 | 分裂 | PASS | C topology |
| V8 | 合并 | PASS | C topology |
| V9 | 精确 | PASS | C HashMap 对照 |
| V10 | 插入替换 | PASS | C differential |
| V11 | 清空恢复 | PASS | C topology |
| V12 | 非 Clone | PASS | C views_and_live_subtree |
| V13 | IPv4 LPM | PASS | C route_examples_and_equal_bounds |
| V14 | IPv6 LPM | PASS | C differential_v6 |
| V15 | 极限长度 | PASS | C topology |
| V16 | Parent | PASS | C route_examples_and_equal_bounds |
| V17 | Ancestors | PASS | C differential |
| V18 | Descendants | PASS | C differential |
| V19 | 有界子树 | PASS | C views_and_live_subtree、P sub |
| V20 | 删除子树游标 | PASS | C views_and_live_subtree |
| V21 | Ord | PASS | C 全序逐项比对 |
| V22 | 区间 | PASS | C differential、equal_bounds |
| V23 | Seek | PASS | C、P seek |
| V24 | Next | PASS | C、P next |
| V25 | 弱一致分页 | PASS | C views_and_live_subtree |
| V26 | 索引定位 | PASS | C million_visits、ordered-query-report |
| V27 | 泛型共享 | PASS | C wrap_and_cancel、P handle |
| V28 | Basic | PASS | C views_and_live_subtree |
| V29 | Ordered | PASS | C views_and_live_subtree |
| V30 | Prefix | PASS | C views_and_live_subtree |
| V31 | 共享视图 | PASS | C 同版本断言 |
| V32 | 三种存储共存 | PASS | soak-current.log、soak-multi.log |
| V33 | 唯一写者与隔离 | PASS | C independent_instances、R |
| V34 | 批原子性 | PASS | P load、R |
| V35 | 通知与版本 | PASS | C logical_changes_only |
| V36 | 溢出与回绕 | PASS | C wrap_and_cancel、independent_instances |
| V37 | IPv4 差分 | PASS | C、width32.ops |
| V38 | IPv6 差分 | PASS | C、width128.ops |
| V39 | 不变量 | PASS | C inspect |
| V40 | 百万基础 | PASS | P random |
| V41 | 百万前缀 | PASS | P prefix、C million_visits |
| V42 | 百万分页 | PASS | P ord-tree、ord-trie |
| V43 | 内存 | PASS | P memory、C retained |
| V44 | 公共开销 | PASS | P generic、prefix、ordered-seek |
| V45 | 并发锁等待 | PASS | P load |
| V46 | CurrentThread | PASS | soak-current.log |
| V47 | MultiThread | PASS | soak-multi.log |
| V48 | 历史性能 | PASS | P control、bench.sha256 |
| V49 | 历史回归 | PASS | R、audit.log、results |
| V50 | 16 组依赖裁剪 | PASS | selections.log、trees |
| V51 | 组网、Startup、五模式 | PASS | topology.log、startup.log、archive.log、runtime-*.log |
| V52 | 边界及安全 | PASS | R check-workspace、audit.log |
| V53 | ARM64 | PASS | 52644492712.json，最终归档另查同 SHA Verify |
| V54 | x86_64 | PASS | 52644492712.json，最终归档另查同 SHA Verify |
| V55 | 报告与证据 | PASS | 九份报告、SHA256SUMS |

## 复现

在干净的 Linux 工作区使用锁定依赖和相同 stable 工具链。需要 iproute2、网络命名空间、无交互 sudo。先在独立的 9d1ad08 检出中执行 cargo test --workspace --all-features --locked 记录 before.log，运行 python3 scripts/t20-build.py 留存 target/t20-measure 为 /tmp/base21，构建 nos-router、nos-management 并启用 nos-management/client，将 Release 的 nos-router、nos-cli 放入 /tmp/old21。切回待测版本后执行以下命令。GitHub jobs JSON 取自对应运行的 Actions jobs API。

```bash
set -eu
E="$PWD/target/verification/t21"
mkdir -p "$E"
T21_TRACE="$E" cargo test --locked -p nos-platform --lib --release patricia -- --include-ignored --nocapture >"$E/nodes-new.log" 2>&1
python3 scripts/t19-compile.py >"$E/compile.log" 2>&1
bash scripts/t19-regression.sh "$E" /tmp/old21
bash scripts/t21-soak.sh "$E"
python3 scripts/t20-build.py
python3 scripts/t21-build.py
python3 scripts/t21-perf.py "$E" /tmp/base21 target/t20-measure
python3 scripts/t21-report.py "$E" perf
python3 scripts/t21-report.py "$E" soak
{ cargo test --locked --workspace && cargo test --locked --workspace --all-features; } >"$E/final-debug.log" 2>&1
python3 scripts/t21-audit.py "$E"
```

本次补充执行 cargo test --locked --workspace 及其 --all-features 组合，依次重定向到同一个 final-debug.log，作为新增两项后的本地确认。bench.sha256 记录两个 T20 对照及两个 T21 测量二进制。soak.sha256 是启动时哈希，audit 脚本核对后续测试追加和重新导出路径的差异。证据中节点日志分为早期 nodes.log 和覆盖完整八项的 nodes-new.log，按后者验收。

单读者长窗口补测用 bash scripts/t21-extended.sh "$E"。程序在临时副本中只把并发写入批数增至 60000。extended.csv 首列为轮次，后续是 load 的操作名与数值列。
