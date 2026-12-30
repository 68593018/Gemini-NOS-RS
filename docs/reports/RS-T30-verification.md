# RS-T30 阶段验收矩阵

仅有修改前证据。FAIL 代表当前分支明确不满足结构要求。未验证的增量行为和迁移对照保留 NOT VERIFIED。审核建议 NOT READY。

|编号|内容|结论|依据|
|---|---|---|---|
|V1|RS-T29正式审核及合入|PASS|RS-T29 矩阵、remote、after、final.json 与 merged.json|
|V2|历史限制完整继承|NOT VERIFIED|CFG-L1～L8、T29-L1～L7 逐号原文待核|
|V3|原任务规划一致性|PASS|roadmap.md 与 RS-ADJ-23 无任务范围冲突|
|V4|修改前性能基线|PASS|修改前基线包、四档内存和两档产品，独立于最终 A/B|
|V5|DataCore无变更|PASS|与 7eee16ea 对照生产目录及依赖无差异|
|V6|Patricia实现无变更|PASS|与 7eee16ea 对照生产目录及依赖无差异|
|V7|Route算法无变更|PASS|与 7eee16ea 对照生产目录及依赖无差异|
|V8|Interface及ConfigCenter无变更|PASS|与 7eee16ea 对照生产目录及依赖无差异|
|V9|Product、CLI、Runtime边界|PASS|与 7eee16ea 对照生产目录及依赖无差异|
|V10|RIB增量变化感知|FAIL|基线审计和 scans.csv，仍走全量协调|
|V11|单条新增|NOT VERIFIED|尚无增量实现及其验收记录|
|V12|单条删除|NOT VERIFIED|尚无增量实现及其验收记录|
|V13|单条修改|NOT VERIFIED|尚无增量实现及其验收记录|
|V14|同键变化合并|NOT VERIFIED|尚无增量实现及其验收记录|
|V15|连续变化收敛|NOT VERIFIED|尚无增量实现及其验收记录|
|V16|批量增量协调|FAIL|基线审计和 scans.csv，仍走全量协调|
|V17|无变化不下发|NOT VERIFIED|尚无增量实现及其验收记录|
|V18|无变化不发布|NOT VERIFIED|尚无增量实现及其验收记录|
|V19|正常路径不全扫RIB|FAIL|基线审计和 scans.csv，仍走全量协调|
|V20|正常路径无全量内核Dump|FAIL|基线审计和 scans.csv，仍走全量协调|
|V21|正常路径不全扫FIB|FAIL|基线审计和 scans.csv，仍走全量协调|
|V22|不复制完整RIB或FIB|FAIL|基线审计和 scans.csv，仍走全量协调|
|V23|内核增量差异计算|FAIL|基线审计和 scans.csv，仍走全量协调|
|V24|内核确认语义|NOT VERIFIED|尚无增量实现及其验收记录|
|V25|FIB增量发布|FAIL|基线审计和 scans.csv，仍走全量协调|
|V26|下发失败|NOT VERIFIED|尚无增量实现及其验收记录|
|V27|确认失败|NOT VERIFIED|尚无增量实现及其验收记录|
|V28|过期结果保护|NOT VERIFIED|尚无增量实现及其验收记录|
|V29|外部路由保护|NOT VERIFIED|尚无增量实现及其验收记录|
|V30|直连本地路由保护|NOT VERIFIED|尚无增量实现及其验收记录|
|V31|外部路由变化|NOT VERIFIED|尚无增量实现及其验收记录|
|V32|RIB重同步|NOT VERIFIED|尚无增量实现及其验收记录|
|V33|Netlink失步恢复|NOT VERIFIED|尚无增量实现及其验收记录|
|V34|恢复期间新变化|NOT VERIFIED|尚无增量实现及其验收记录|
|V35|Startup冷启动|NOT VERIFIED|尚无增量实现及其验收记录|
|V36|逐批差分|NOT VERIFIED|尚无增量实现及其验收记录|
|V37|随机差分|NOT VERIFIED|尚无增量实现及其验收记录|
|V38|内存性能|NOT VERIFIED|尚无增量实现及其验收记录|
|V39|真实产品性能|NOT VERIFIED|尚无增量实现及其验收记录|
|V40|差异计算性能|NOT VERIFIED|尚无增量实现及其验收记录|
|V41|FIB确认性能|NOT VERIFIED|尚无增量实现及其验收记录|
|V42|四会话CLI|NOT VERIFIED|尚无增量实现及其验收记录|
|V43|大范围接口变化|NOT VERIFIED|尚无增量实现及其验收记录|
|V44|冷启动异常|NOT VERIFIED|尚无增量实现及其验收记录|
|V45|CPU、RSS、PSS|NOT VERIFIED|尚无增量实现及其验收记录|
|V46|多线程模式|NOT VERIFIED|尚无增量实现及其验收记录|
|V47|双模式长稳|NOT VERIFIED|尚无增量实现及其验收记录|
|V48|百次启停及零残留|NOT VERIFIED|尚无增量实现及其验收记录|
|V49|三路由器两主机|NOT VERIFIED|尚无增量实现及其验收记录|
|V50|历史完整回归|NOT VERIFIED|尚无增量实现及其验收记录|
|V51|ARM64-CI|NOT VERIFIED|尚无增量实现及其验收记录|
|V52|x86_64-CI|NOT VERIFIED|尚无增量实现及其验收记录|
|V53|架构及限制文档|PASS|总体架构已记录现状，限制清单保留开放项|
|V54|原始证据完整可复算|NOT VERIFIED|本次仅提交修改前阶段证据，最终验收待执行|
|V55|最终远端及CI|NOT VERIFIED|本次仅提交修改前阶段证据，最终验收待执行|
|V56|边界及工作区|NOT VERIFIED|本次仅提交修改前阶段证据，最终验收待执行|
