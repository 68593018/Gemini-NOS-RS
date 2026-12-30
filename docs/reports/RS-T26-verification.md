# RS-T26 自动验收

从仓库根执行。证据路径相对 [RS-T26](evidence/RS-T26/)。历史回归原始目录打包于 legacy.tar.gz，复核前在证据目录解包。命令后的测试名用于定位。

|编号|项目|命令|结果|证据|
|---|---|---|---|---|
|V1|基线与快进|`git merge-base --is-ancestor 65b520b 6825b00 + tools/t23/ci.py`|PASS|ff.txt, base.json, main.json|
|V2|强类型历史|`scripts/t26.sh check · actual_preimage_and_rule_recheck`|PASS|public.log|
|V3|真实前后值|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V4|跨表记录|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V5|空及幂等|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V6|冲突及拒绝|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V7|补偿后无记录|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V8|关闭历史|`scripts/t26.sh check · startup_is_exclusive_and_save_is_silent`|PASS|public.log|
|V9|事务上限|`scripts/t26.sh check · limits_and_gap`|PASS|tests.log|
|V10|累计上限|`scripts/t26.sh check · limits_and_gap`|PASS|tests.log|
|V11|淘汰边界|`scripts/t26.sh check · limits_and_gap`|PASS|tests.log|
|V12|超限缺口|`scripts/t26.sh check · limits_and_gap`|PASS|tests.log|
|V13|一致读|`scripts/t26.sh check · linearized_inverse`|PASS|tests.log|
|V14|登记故障唤醒|`scripts/t26.sh check · panic_during_registration`|PASS|tests.log|
|V15|单版本|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V16|多版本|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V17|同键合并|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V18|跨表回滚|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V19|重新校验|`scripts/t26.sh check · actual_preimage_and_rule_recheck`|PASS|public.log|
|V20|回滚补偿|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V21|新版本|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V22|记录与通知|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V23|不可达拒绝|`scripts/t26.sh check · limits_and_gap`|PASS|tests.log|
|V24|并发顺序|`scripts/t26.sh check · linearized_inverse`|PASS|tests.log|
|V25|现有候选|`scripts/t26.sh check · images_and_inverse`|PASS|tests.log|
|V26|实例隔离|`scripts/t26.sh check · independent_centers_and_read_scope`|PASS|tests.log|
|V27|类型与存储|`scripts/t26.sh check · patricia`|PASS|tests.log|
|V28|复杂键|`scripts/t26.sh check · example t26`|PASS|example.log|
|V29|一致保存|`scripts/t26.sh check · save_failures_and_order`|PASS|tests.log|
|V30|解耦|`scripts/t26.sh check · startup_is_exclusive_and_save_is_silent`|PASS|public.log|
|V31|并发保存|`scripts/t26.sh check · save_failures_and_order`|PASS|tests.log|
|V32|保存与回滚|`scripts/t26.sh check · save_failures_and_order`|PASS|tests.log|
|V33|CRC及替换|`scripts/t26.sh check · save_failures_and_order`|PASS|tests.log|
|V34|写入故障|`scripts/t26.sh check · save_failures_and_order`|PASS|tests.log|
|V35|恢复|`scripts/t26.sh check · save_failures_and_order`|PASS|tests.log|
|V36|缺失文件|`scripts/t26.sh check · example t26`|PASS|example.log|
|V37|格式损坏|`scripts/t26.sh check · startup_rejection`|PASS|tests.log|
|V38|未知表及重复键|`scripts/t26.sh check · startup_rejection`|PASS|tests.log|
|V39|字段和外键|`scripts/t26.sh check · startup_rejection`|PASS|tests.log|
|V40|失败隔离|`scripts/t26.sh check · startup_is_exclusive_and_save_is_silent`|PASS|public.log|
|V41|恢复版本|`scripts/t26.sh check · save_failures_and_order`|PASS|tests.log|
|V42|初始同步|`scripts/t26.sh check · example t26`|PASS|example.log|
|V43|百万增量|`scripts/t26.sh check · million_incremental`|PASS|tests.log|
|V44|释放淘汰值|`scripts/t26.sh check · evicted_values_are_released`|PASS|public.log|
|V45|交替对照|`scripts/t26.sh pair`|PASS|pair.csv, pair-summary.csv|
|V46|回滚性能|`scripts/t26.sh perf`|PASS|raw.csv, raw-summary.csv|
|V47|文件性能|`scripts/t26.sh perf`|PASS|raw.csv, raw-summary.csv|
|V48|CurrentThread|`scripts/t26.sh soak · current`|PASS|current.log, threads.log|
|V49|MultiThread|`scripts/t26.sh soak · multi`|PASS|multi.log, threads.log|
|V50|历史回归|`scripts/t26.sh regression + legacy-soak`|PASS|legacy/history/verify.log, t23–25/|
|V51|独立构建|`scripts/t26.sh regression · t18-build.py`|PASS|legacy/history/selections.log, trees/|
|V52|组网及旧恢复|`scripts/t26.sh regression · t19-regression.sh`|PASS|legacy/history/results, topology.log, archive.log|
|V53|双架构|`GitHub Actions Verify · tools/t23/ci.py`|PASS|rs-t26.json, arm64/, x86_64/|
|V54|交付边界|`scripts/t26.sh check + verify`|PASS|api.log, public.log, docs/reports/|
