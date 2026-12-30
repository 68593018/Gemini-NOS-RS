# RS-T22 验收索引

[原始证据](evidence/RS-T22/) 中的日志对应本次实测。V49 随每次 push 重新判定。文档所在提交无法自包含其 SHA 与后发的 Actions 运行号，最终提交使用交付回执和文末独立核验命令定位。

| 编号 | 验收项 | 结论 | 证据 |
|---|---|---|---|
| V1 | 基线与快进 | PASS | 52646040669.json、52648695399.json、base.log |
| V2 | 四表共存 | PASS | soak-current.log、soak-multi.log |
| V3 | 基础存储 | PASS | verify.log、public-release.log |
| V4 | 有序索引 | PASS | btree、native_trait_and_public_ranges_match_predicate |
| V5 | 前缀索引 | PASS | nodes.log、width32.ops、width128.ops |
| V6 | 唯一写端 | PASS | compile.log 的 writer-clone、writer-move |
| V7 | 借用和非Clone | PASS | compile.log 的 escape、no-clone，verify.log |
| V8 | 批量原子可见 | PASS | readers_registration_and_resync_during_batch、四表 epoch |
| V9 | 版本与合并 | PASS | batch_tests、public_wrap、wrap_and_cancel |
| V10 | 独立确认 | PASS | partial_and_simultaneous_overflow_independent_acknowledgements |
| V11 | 溢出与恢复 | PASS | overflow_is_local_sticky_and_recoverable、四表日志 |
| V12 | 目录与实例 | PASS | compile.log、capabilities.log、views_and_live_subtree |
| V13 | Reader基线 | PASS | single.csv、raw.csv |
| V14 | 开销分解 | PASS | single.csv 的 lock、direct、dyn，alloc.log |
| V15 | Reader评估 | PASS | optimization-report 第一节 |
| V16 | 同步基线 | PASS | single.csv 的 walk、resync 系列 |
| V17 | 动态行回调 | PASS | measure.rs 计数断言、alloc.log、load.csv 的 sync |
| V18 | 同步评估 | PASS | optimization-report 第二节、wait-alloc.log |
| V19 | 游标计数 | PASS | cursor-base.csv |
| V20 | 末键候选 | PASS | cursor-last.csv、build.log、pages.csv、repeat.csv |
| V21 | 删除后继 | PASS | pages.csv 的 deleted、ordered_range_seek_next_deleted_cursor_and_gaps |
| V22 | 子前缀区间 | PASS | views_and_live_subtree、pages.csv 的 sub |
| V23 | 弱一致性 | PASS | pages_are_live_and_bounded、四表增删改、load.csv |
| V24 | 四档页长 | PASS | pages.csv、load.csv |
| V25 | 写等分布 | PASS | latency.csv、repeat.csv |
| V26 | 多读者 | PASS | load.csv 的 exact、lpm |
| V27 | 多订阅 | PASS | load.csv 的 ack、mixed 和最终版本断言 |
| V28 | 非法前缀 | PASS | faults.log 的 ingress、invalid_order_is_detectable，仅模拟契约 |
| V29 | 单写异常 | PASS | faults.log 的 batch=false |
| V30 | 批量异常 | PASS | faults.log 的 batch=true |
| V31 | 回调异常 | PASS | unwinding_tasks_and_callback_isolation |
| V32 | 中毒访问 | PASS | invalid_single_and_interrupted_batch |
| V33 | 异常退出 | PASS | write_panic_wakes_waiters_and_invalidates_pending_changes、faults.log |
| V34 | 隔离 | PASS | unwinding_tasks_and_callback_isolation |
| V35 | 百万项基础 | PASS | raw.csv、single.csv |
| V36 | 百万项有序 | PASS | raw.csv 的 ord-tree、ord-trie，pages.csv |
| V37 | 百万项前缀 | PASS | raw.csv 的 prefix、nodes.log |
| V38 | Entry大小 | PASS | single.csv 的 hash16、64、128、256 |
| V39 | 内存与资源 | PASS | directory.jsonl、single.csv、alloc.log、四表采样 |
| V40 | 波动复测 | PASS | load.csv 与 repeat.csv 的 HashMap |
| V41 | 独立对照 | PASS | pages.csv、repeat.csv、optimization-report |
| V42 | 单线程1800秒 | PASS | soak-current.log |
| V43 | 多线程1800秒 | PASS | soak-multi.log |
| V44 | 历史回归 | PASS | before.log、verify.log、audit.log |
| V45 | 构建裁剪 | PASS | selections.log、trees |
| V46 | 实际拓扑及启动 | PASS | router.log、topology.log、startup.log、archive.log |
| V47 | 五种Runtime | PASS | runtime-*.log |
| V48 | 架构范围 | PASS | audit.log、soak.sha256、git diff |
| V49 | 双架构CI | 见回执 | 52651402399.json 仅覆盖 99ca0aa，最终提交见交付回执 |
| V50 | 收尾与归档 | 见回执 | data-core-acceptance、SHA256SUMS 和交付回执 |

## 复现和证据格式

在仓库根目录执行。Linux 组网需隔离测试环境和 sudo，分配探针需 bpftrace。先在 main 基线上保存 before.log、base.log 与 CI jobs 元数据，并用 T21 程序采集 raw.csv。之后切到验收分支。性能程序按阶段串行，避免同时跑编译任务。历史选择构建及网络回归会生成大量临时文件。

```bash
set -euo pipefail
source ~/.cargo/env
E=$PWD/target/verification/t22
mkdir -p "$E"
cargo test --locked --workspace >"$E/before.log" 2>&1
python3 scripts/t21-build.py
python3 scripts/t21-perf.py "$E"
# 在 rs-t22 下继续
bash scripts/t22-regression.sh "$E"
bash scripts/t22-soak.sh "$E"
python3 scripts/t19-directory.py >"$E/directory.jsonl"
bash scripts/t19-alloc.sh target/release/examples/t19-{generic,public} >"$E/wait-alloc.log"
bash scripts/t22-alloc.sh >"$E/alloc.log" 2>&1
bash scripts/t22-fixed.sh >"$E/reader-fixed.csv"
python3 scripts/t22-build.py >"$E/build.log" 2>&1
for v in base last; do target/t22-"$v" cursor 1 >"$E/cursor-$v.csv"; done
for phase in single pages load repeat; do python3 scripts/t22-perf.py "$E" "$phase"; done
python3 scripts/t22-perf.py "$E" idle
python3 scripts/t22-recheck.py "$E"
python3 scripts/t22-report.py "$E"
```

raw.csv 按 trial、位宽、规模、模式、分布、墙钟秒、CPU 秒、操作、指标排列。一般为次数、平均 ns、每秒操作，build 末项为总 ns，memory 为删除后行数及前、满、删除后 RSS/PSS KiB。详见 tools/t21/measure.rs。single、pages 为 trial、构建、用例、规模、墙钟秒、CPU 秒、操作、次数、总 ns、平均 ns。内存行改为 RSS、PSS、线程、FD。load 和 repeat 在规模后增加后端及负载，规模通常为读者数，sync 为表长。指标依次为样本数、总窗口 ns、每秒次数、P50、P95、P99、P99.9、最大 ns。statistics.csv 的字段号从操作名后第一列起算，末列附加 CPU 百分比。load 的 held、wait 行复用吞吐分母，吞吐请看 read、write 和 ack。预热与正式数据均保留。

对本交付归档执行以下检查。最后一条使用与 HEAD 对应的 Actions jobs JSON，动态验证 V49。未执行的业务 Prefix 验证、硬件计数和生产业务负载均为 NOT VERIFIED，不用历史结果补齐。

```bash
E=docs/reports/evidence/RS-T22
(cd "$E" && sha256sum -c SHA256SUMS)
python3 scripts/t22-audit.py "$E"
python3 scripts/t22-audit.py "$E" /path/to/final-jobs.json
```
