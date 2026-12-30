# RS-T30 阶段验收矩阵

R1 沿用原编号。仅有修改前证据及隔离 Netlink 反例。FAIL 代表当前分支明确不满足结构要求。未验证的增量行为和迁移对照保留 NOT VERIFIED。审核建议 NOT READY。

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
|V11|单条排他新增|NOT VERIFIED|实验 01、05、06 仅覆盖 Linux 操作，未验证增量 FIB|
|V12|单条安全删除|FAIL|无查询精确删除无法排除外部同属性重建，09、10|
|V13|单条安全修改|FAIL|预查后外部接管仍被覆盖，07、08|
|V14|同键变化合并|NOT VERIFIED|尚无增量实现及其验收记录|
|V15|连续变化收敛|NOT VERIFIED|尚无增量实现及其验收记录|
|V16|批量增量协调|FAIL|基线审计和 scans.csv，仍走全量协调|
|V17|无变化不下发|NOT VERIFIED|尚无增量实现及其验收记录|
|V18|无变化不发布|NOT VERIFIED|尚无增量实现及其验收记录|
|V19|正常路径不全扫RIB|FAIL|基线审计和 scans.csv，仍走全量协调|
|V20|正常路径无内核路由读取|FAIL|原实现执行 Dump，零局部查询也为必要条件|
|V21|正常路径不全扫FIB|FAIL|基线审计和 scans.csv，仍走全量协调|
|V22|不复制完整RIB或FIB|FAIL|基线审计和 scans.csv，仍走全量协调|
|V23|按同键 RIB 与 FIB 计算|FAIL|基线仍扫描内核与私有副本|
|V24|静态写 ACK 后确认|NOT VERIFIED|已测 ACK 行为，未验证 ACK 驱动的 FIB 更新|
|V25|FIB增量发布|FAIL|基线审计和 scans.csv，仍走全量协调|
|V26|明确拒绝及部分成功|NOT VERIFIED|01～06 有拒绝样本，未测生产部分成功|
|V27|未知结果恢复|NOT VERIFIED|未执行响应丢失或不确定结果恢复|
|V28|过期结果保护|NOT VERIFIED|尚无增量实现及其验收记录|
|V29|外部共存与所有权保护|FAIL|05 支持共存，07～10 证伪直接复用接口的无条件安全性|
|V30|直连本地路由保护|NOT VERIFIED|尚无增量实现及其验收记录|
|V31|外部干预及恢复|NOT VERIFIED|反例不等价于已验证恢复|
|V32|仅 RIB 溢出重比两表|NOT VERIFIED|不得自动判定 Linux 失步|
|V33|通知失步与自身回声|NOT VERIFIED|不得忽略 ENOBUFS，未测 B 版|
|V34|恢复期间新变化|NOT VERIFIED|尚无增量实现及其验收记录|
|V35|Startup冷启动|NOT VERIFIED|尚无增量实现及其验收记录|
|V36|逐批差分|NOT VERIFIED|尚无增量实现及其验收记录|
|V37|随机差分|NOT VERIFIED|尚无增量实现及其验收记录|
|V38|内存性能|NOT VERIFIED|尚无增量实现及其验收记录|
|V39|真实产品性能|NOT VERIFIED|尚无增量实现及其验收记录|
|V40|差异计算性能|NOT VERIFIED|尚无增量实现及其验收记录|
|V41|ACK、FIB 与独立内核生效时间|NOT VERIFIED|缺少新口径对照|
|V42|四会话CLI|NOT VERIFIED|尚无增量实现及其验收记录|
|V43|大范围接口变化|NOT VERIFIED|尚无增量实现及其验收记录|
|V44|冷启动 Ready 后失步|NOT VERIFIED|基线 20/20，缺 R1 对照|
|V45|CPU、RSS、PSS|NOT VERIFIED|尚无增量实现及其验收记录|
|V46|多线程模式|NOT VERIFIED|尚无增量实现及其验收记录|
|V47|双模式长稳|NOT VERIFIED|尚无增量实现及其验收记录|
|V48|百次启停及零残留|NOT VERIFIED|尚无增量实现及其验收记录|
|V49|三路由器两主机|NOT VERIFIED|尚无增量实现及其验收记录|
|V50|历史完整回归|NOT VERIFIED|尚无增量实现及其验收记录|
|V51|ARM64-CI|NOT VERIFIED|尚无增量实现及其验收记录|
|V52|x86_64-CI|NOT VERIFIED|尚无增量实现及其验收记录|
|V53|架构及限制文档|PASS|记录 RS-ADJ-33、34 和安全例外申请|
|V54|原始证据完整可复算|NOT VERIFIED|本次仅提交修改前阶段证据，最终验收待执行|
|V55|最终远端及CI|NOT VERIFIED|本次仅提交修改前阶段证据，最终验收待执行|
|V56|边界及工作区|NOT VERIFIED|本次仅提交修改前阶段证据，最终验收待执行|


## R1 修订映射

未列编号保持原义。V12、V13、V29 的 FAIL 指候选操作不满足外部保护前提。未将它们归为已部署产品事故。V51、V52、V55 保留给实际增量交付。基线版本及本次反例提交的 CI 不代替产品验收。原矩阵见 ef296c9。

|编号|原项|现项|依据|
|---|---|---|---|
|V11|单条新增|单条排他新增|RS-ADJ-33、34 与 R1.1|
|V12|单条删除|单条安全删除|RS-ADJ-33、34 与 R1.1|
|V13|单条修改|单条安全修改|RS-ADJ-33、34 与 R1.1|
|V20|正常路径无全量内核Dump|正常路径无内核路由读取|RS-ADJ-33|
|V23|内核增量差异计算|按同键 RIB 与 FIB 计算|RS-ADJ-33|
|V24|内核确认语义|静态写 ACK 后确认|RS-ADJ-33|
|V26|下发失败|明确拒绝及部分成功|RS-ADJ-33|
|V27|确认失败|未知结果恢复|RS-ADJ-33|
|V29|外部路由保护|外部共存与所有权保护|RS-ADJ-33、34 与 R1.1|
|V31|外部路由变化|外部干预及恢复|RS-ADJ-33|
|V32|RIB重同步|仅 RIB 溢出重比两表|RS-ADJ-33|
|V33|Netlink失步恢复|通知失步与自身回声|RS-ADJ-33|
|V41|FIB确认性能|ACK、FIB 与独立内核生效时间|RS-ADJ-33|
|V44|冷启动异常|冷启动 Ready 后失步|RS-ADJ-33|
|V53|架构及限制文档|架构及限制文档|RS-ADJ-33、34 与 R1.1|
