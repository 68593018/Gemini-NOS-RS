# RS-T25 自动验收

命令均从仓库根执行。证据相对 [本阶段目录](evidence/RS-T25/)，测试名用于定位。V46 仅检查交付前提，下一阶段须待正式裁决。

|编号|项目|命令|结果|证据|
|---|---|---|---|---|
|V1|基线及快进|`git merge-base --is-ancestor fdab5ba 65b520b + GitHub Actions`|PASS|ff.txt, main.json, rs-t24.json|
|V2|强类型|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V3|存储无关|`scripts/t25.sh check · trie`|PASS|tests.log|
|V4|实例与表绑定|`scripts/t25.sh check · independent_centers_and_read_scope`|PASS|tests.log|
|V5|访问边界|`scripts/t25.sh check`|PASS|doc.log, api.log, edges.log|
|V6|初始同步|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V7|新增|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V8|修改|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V9|删除|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V10|多键|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V11|跨表同版本|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V12|空事务|`scripts/t25.sh check · effective_only`|PASS|tests.log|
|V13|幂等|`scripts/t25.sh check · effective_only`|PASS|tests.log|
|V14|冲突|`scripts/t25.sh check · effective_only`|PASS|tests.log|
|V15|校验失败|`scripts/t25.sh check · effective_only`|PASS|tests.log|
|V16|Undo|`scripts/t25.sh check · effective_only`|PASS|tests.log|
|V17|故障|`scripts/t25.sh check · parked_faults`|PASS|tests.log|
|V18|并发顺序|`scripts/t25.sh check · concurrent_registration_and_take`|PASS|tests.log|
|V19|原子读取|`scripts/t25.sh check · concurrent_registration_and_take`|PASS|tests.log|
|V20|热键|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V21|混合合并|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V22|独立消费|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V23|无关表|`scripts/t25.sh check · no_spurious_wake`|PASS|tests.log|
|V24|版本跳跃|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V25|有界去重|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V26|溢出|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V27|慢消费者|`scripts/t25.sh check · merge_overflow_close`|PASS|tests.log|
|V28|注册竞争|`scripts/t25.sh check · concurrent_registration_and_take`|PASS|tests.log|
|V29|同步竞争|`scripts/t25.sh check · racing_snapshot`|PASS|tests.log|
|V30|确认竞争|`scripts/t25.sh check · concurrent_registration_and_take`|PASS|tests.log|
|V31|取消等待|`scripts/t25.sh check · effective_only`|PASS|tests.log|
|V32|释放|`scripts/t25.sh check · concurrent_registration_and_take`|PASS|tests.log|
|V33|故障唤醒|`scripts/t25.sh check · parked_faults`|PASS|tests.log|
|V34|实例隔离|`scripts/t25.sh check · parked_faults`|PASS|tests.log|
|V35|跨表视图|`scripts/t25.sh check · concurrent_registration_and_take`|PASS|tests.log|
|V36|百万增量|`scripts/t25.sh check · million_incremental`|PASS|tests.log|
|V37|性能内存|`scripts/t25.sh perf + latency`|PASS|perf.csv, memory.csv, latency.csv|
|V38|同步尾延迟|`scripts/t25.sh perf`|PASS|perf.log|
|V39|交替基线|`scripts/t25.sh pair`|PASS|pair.csv, isolated.csv|
|V40|CurrentThread|`scripts/t25.sh soak`|PASS|current.log|
|V41|MultiThread|`scripts/t25.sh soak`|PASS|multi.log|
|V42|工作区回归|`scripts/t25.sh regression`|PASS|history/results, rs-t25.json|
|V43|独立构建|`scripts/t25.sh regression`|PASS|history/results, rs-t25.json|
|V44|组网及恢复|`scripts/t25.sh regression`|PASS|history/results, rs-t25.json|
|V45|双架构|`GitHub Actions Verify`|PASS|rs-t25.json, arm64/, x86_64/|
|V46|边界及交付|`scripts/t25.sh check + verify`|PASS|boundary.log, example.log|
