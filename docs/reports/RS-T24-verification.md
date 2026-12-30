# RS-T24 自动化验收

[基线 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52662545291)、[main CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52665259328) 和 [生产代码双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52666957800) 已按提交、分支和作业核对。
代码版本为 `2f7f72c3a274130e7f15c51d32a65765023ef2d0`，归档提交的独立 CI 在最终交付消息中给出。
[证据目录](evidence/RS-T24/) 的 tests.log 包含预期且已捕获的故障注入 Panic。
V47、V48 自动检查源码边界和文件清单，设计语义另经人工可复核的源码分析。

|编号|项目|结果|测试或证据|
|---|---|---|---|
|V1|基线与快进|PASS|ff.txt / main.json / t23.json|
|V2|事务边界|PASS|barrier_atomic_reads|
|V3|缓存表保护|PASS|barrier_atomic_reads|
|V4|Candidate取值|PASS|barrier_atomic_reads|
|V5|读一致性|PASS|barrier_atomic_reads|
|V6|锁顺序及重入|PASS|lock_order_and_reentry|
|V7|新增|PASS|mutations_conflict_idempotence_aba|
|V8|修改|PASS|mutations_conflict_idempotence_aba|
|V9|删除|PASS|mutations_conflict_idempotence_aba|
|V10|多键提交|PASS|undo_and_retry|
|V11|跨表提交|PASS|validation_retry_and_final_view|
|V12|不同键并发|PASS|parallel_writers|
|V13|同键冲突|PASS|parallel_writers|
|V14|新增及删除冲突|PASS|mutations_conflict_idempotence_aba|
|V15|相同目标|PASS|mutations_conflict_idempotence_aba|
|V16|空事务与无变化|PASS|mutations_conflict_idempotence_aba|
|V17|部分幂等|PASS|exact_idempotent_view_and_preimage|
|V18|ABA|PASS|mutations_conflict_idempotence_aba|
|V19|跨实例拒绝|PASS|mutations_conflict_idempotence_aba|
|V20|模型复验|PASS|validation_retry_and_final_view|
|V21|单表业务约束|PASS|validation_retry_and_final_view|
|V22|跨表约束|PASS|validation_retry_and_final_view|
|V23|最终视图|PASS|validation_retry_and_final_view|
|V24|校验拒绝|PASS|validation_retry_and_final_view|
|V25|跨表原子可见|PASS|barrier_atomic_reads|
|V26|统一版本与溢出|PASS|mutations_conflict_idempotence_aba|
|V27|失败不推进版本|PASS|undo_and_retry|
|V28|Undo恢复|PASS|undo_and_retry|
|V29|跨表部分写入恢复|PASS|barrier_atomic_reads|
|V30|Undo失败|PASS|undo_failure_and_poison|
|V31|存储异常与中毒|PASS|storage_panic_and_poison|
|V32|缓存故障感知|PASS|read_panic_fails_closed|
|V33|独立实例和运行表|PASS|undo_failure_and_poison|
|V34|百万表单键|PASS|perf.csv / summary.csv|
|V35|多键多表|PASS|perf.csv / summary.csv|
|V36|无全表复制和扫描|PASS|bounded_transaction|
|V37|Undo增量空间|PASS|perf.csv / summary.csv|
|V38|双层锁与编辑回归|PASS|pair.csv / perf.csv|
|V39|多Candidate并发|PASS|parallel_writers|
|V40|Reader与Commit|PASS|independent_centers_and_read_scope|
|V41|CurrentThread600秒|PASS|current.log|
|V42|MultiThread600秒|PASS|multi.log|
|V43|历史工作区与DataCore|PASS|code.json|
|V44|真实组网与Startup|PASS|topology.log / startup.log|
|V45|依赖与裁剪|PASS|edges.log / code.json|
|V46|双架构CI|PASS|code.json|
|V47|通知衔接|PASS|transaction.rs / design.md|
|V48|架构及证据|PASS|verify.py / 文件差异|

## 复现

使用 scripts/t24.sh 加 check、regression、pair、perf、soak 子命令，第二参数为证据目录。
regression 先运行 cargo build --locked --release --workspace --all-features。
pair 需包含基线历史，perf 和 soak 分开运行。CI 证据由 tools/t23/ci.py RUN BRANCH SHA 获取。
python3 tools/t24/perf.py docs/reports/evidence/RS-T24 生成性能报告及 summary.csv。
python3 tools/t24/verify.py 复核归档、生成可靠性报告并输出本表。
