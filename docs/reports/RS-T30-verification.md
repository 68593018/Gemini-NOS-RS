# RS-T30 验收矩阵

[正式审核和关闭](RS-T30-architecture-review.md) · [交付复核](evidence/RS-T30/closure/matrix)。原始证据路径相对 [R2](evidence/RS-T30/R2) 或其 raw.tar.gz。交付引用和 CI 见 [closure](evidence/RS-T30/closure)。

|编号|内容|结论|依据|
|---|---|---|---|
|V1|RS-T29正式审核及合入|PASS|RS-T29 合入回执与 main 引用|
|V2|历史限制完整继承|NOT VERIFIED|限制清单已继承，CFG-L1～L8、T29-L1～L7 正式原文缺失|
|V3|原任务规划一致性|PASS|原规划与 RS-ADJ-33～36|
|V4|修改前性能基线|PASS|ef296c95 基线、SHA256SUMS|
|V5|DataCore无变更|PASS|git diff 7eee16ea，Data Core 无变化|
|V6|Patricia实现无变更|PASS|git diff 7eee16ea，Patricia 无变化|
|V7|Route算法无变更|PASS|git diff 7eee16ea，Route 无变化|
|V8|Interface及ConfigCenter无变更|PASS|git diff 7eee16ea，Interface 与配置无变化|
|V9|Product、CLI、Runtime边界|PASS|git diff 7eee16ea，装配、CLI、部署未改|
|V10|RIB增量变化感知|PASS|Changes 键集与 structure.csv|
|V11|单条排他新增|PASS|direct、diff、structure.csv|
|V12|按已确认路径精确删除|PASS|direct、ack、不同 metric 保留|
|V13|独占位置一次直接 Replace|PASS|direct、timing.csv、独立 NEW 与 DEL 计数|
|V14|同键变化合并|PASS|diff 每批同前缀删除再加，结构计数|
|V15|连续变化收敛|PASS|ack 步骤 1～12、replayed|
|V16|批量增量协调|PASS|批量 10、100、1000 与逐批核对|
|V17|无变化不下发|PASS|ack 同值时写次数保持 1|
|V18|无变化不发布|PASS|ack 同值 FIB 版本断言|
|V19|正常路径不全扫RIB|PASS|structure.csv 单键 rib_scan 为 0|
|V20|无内核查询及所有权预查|PASS|structure.csv、Linux 直接写调用链审计|
|V21|正常路径不全扫FIB|PASS|structure.csv 单键 fib_scan 为 0|
|V22|不复制完整RIB或FIB|PASS|Manager::chunk 两次 with_entry，删除 published 与 owned|
|V23|按同键 RIB 与 FIB 计算|PASS|operation 与 memory.csv|
|V24|静态 ACK 成功后确认|PASS|ack 真实成功与结果未知注入|
|V25|FIB增量发布|PASS|structure.csv 单键 fib_ops 为 1|
|V26|明确拒绝及部分成功|PASS|functional 部分拒绝、ack 拒绝保留旧值|
|V27|未知结果恢复|PASS|ack 步骤 8～10 和异常重开核对|
|V28|过期结果保护|PASS|串行分组检查、重绑和同键更新|
|V29|约束内的共存及位置保护|PASS|direct、recovery、diff、历史残留拒接管|
|V30|直连本地路由保护|PASS|kernel_lifecycle 与直连单测|
|V31|检测失步及异常恢复|PASS|recovery、ack、历史外部替换实验|
|V32|仅 RIB 溢出重比两表|PASS|structure.csv 溢出计数与 route_dump 分离|
|V33|回声去重与 ENOBUFS 恢复|PASS|cold.csv、强制 ENOBUFS 及恢复|
|V34|恢复期间新变化|PASS|重连重读最新 RIB、ack 与重绑|
|V35|Startup冷启动|PASS|cold 20 轮与 startup 回归|
|V36|逐批差分|PASS|逐批状态独立核对和原始 CHECK|
|V37|随机差分|PASS|种子 304242 重放，逐行差异为空|
|V38|内存性能|PASS|memory.csv 四档|
|V39|真实产品性能|PASS|timing.csv 两档正式五轮|
|V40|差异计算性能|PASS|10K 计算对照见性能报告|
|V41|ACK、FIB 与独立内核生效时间|PASS|诊断分段与独立通知观测、主表验证|
|V42|四会话CLI|PASS|长稳四会话及 timing.csv|
|V43|大范围接口变化|PASS|normal 系列 10K down、up|
|V44|冷启动 Ready 后失步|PASS|cold.csv 对照，限制继续开放|
|V45|CPU、RSS、PSS|PASS|timing.csv、stability.md|
|V46|多线程模式|PASS|regression/history/runtime 五种模式|
|V47|双模式长稳|PASS|soak-current、soak-2|
|V48|百次启停及零残留|PASS|两模式各 50 次重启，退出任务 0|
|V49|三路由器两主机|PASS|topology、TCP、UDP、Ping|
|V50|历史完整回归|PASS|regression/history/results、prefix、replay.log|
|V51|ARM64-CI|PASS|交付复核 53344841b1c8fcada1c968bb147e45391089d7d6，remote、final.json 与 Verify 52861325572|
|V52|x86_64-CI|PASS|交付复核 53344841b1c8fcada1c968bb147e45391089d7d6，remote、final.json 与 Verify 52861325572|
|V53|架构及限制文档|PASS|总体说明、正式裁决、已知限制|
|V54|原始证据完整可复算|PASS|原始归档、SHA256SUMS、stats.py 复算|
|V55|最终远端及CI|PASS|交付复核 53344841b1c8fcada1c968bb147e45391089d7d6，remote、final.json 与 Verify 52861325572|
|V56|边界及工作区|PASS|交付复核 53344841b1c8fcada1c968bb147e45391089d7d6，remote、final.json 与 Verify 52861325572|

## R2 修订映射

|编号|R1 解释|R2 正式口径|依据|
|---|---|---|---|
|V11、V29|所有外部竞争都必须防御|同位置排他 Add，拒绝接管，允许其他 metric|RS-ADJ-35|
|V12|删除必须排除任意同属性重建|按已确认路径精确删除，禁止外部等值重建|RS-ADJ-35|
|V13|覆盖竞争未决|独占前提下一次直接 Replace，不预查、不先删除|RS-ADJ-34～36|
|V20、V23|按键比较，无内核读取|FIB 是比较基线，正常路径连局部读取和所有权预查也禁止|RS-ADJ-33、36|
|V24～V28|静态写 ACK 确认|仅按实际成功差异分组发布，拒绝保留有效旧值，旧值失信或结果未知恢复|RS-ADJ-33、36|
|V31～V34、V44|外部干预和通知失步|区分普通回声、RIB 溢出和内核失步，违规竞争保留为限制|RS-ADJ-33、35|
|V41|独立内核生效时间|独立观察通知到达和全量核对，明确观测误差|RS-ADJ-33|

## R1 修订映射（历史记录）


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
