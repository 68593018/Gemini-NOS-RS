# RS-T28 验收矩阵

[证据解包及复算](RS-T28-summary.md)。CI 归档使用受测代码版本，交付提交另核对完整 SHA。

|编号|项目|结果|证据或判据|
|---|---|---|---|
|V1|合并与基线|PASS|refs、merge.log、after-refs、t27.json、main.json、A.host|
|V2|配置专项关闭与遗留编号|NOT VERIFIED|RS-T27-closure.md，正式审核编号与内容待逐条核对|
|V3|Patricia基线|PASS|t21-t22、patricia.log、迁移审计|
|V4|PrefixKey|PASS|prefix.log · prefix_contract|
|V5|边界与规范化|PASS|prefix.log · prefix_contract|
|V6|RIB迁移|PASS|route/src/lib.rs、prefix.log|
|V7|FIB迁移|PASS|forwarding/src/lib.rs、prefix.log|
|V8|实例独立|PASS|prefix.log · independent_business_tables|
|V9|业务选择|PASS|before.txt、after.txt、product.rs|
|V10|Product边界|PASS|before.txt、after.txt、product.rs|
|V11|RIB唯一写者|PASS|config/history/compile.log、prefix.log|
|V12|FIB唯一写者|PASS|config/history/compile.log、prefix.log|
|V13|精确|PASS|prefix.log · check、public_and_static_handles|
|V14|LPM|PASS|prefix.log · check、public_and_static_handles|
|V15|父与祖先|PASS|prefix.log · check、public_and_static_handles|
|V16|后代|PASS|prefix.log · check、public_and_static_handles|
|V17|有序遍历|PASS|prefix.log · check、public_and_static_handles|
|V18|范围与定位|PASS|prefix.log · check、public_and_static_handles|
|V19|分页|PASS|prefix.log · independent_business_tables、batches_are_atomic_and_subtree_pages_are_bounded|
|V20|游标删除|PASS|prefix.log · independent_business_tables、batches_are_atomic_and_subtree_pages_are_bounded|
|V21|索引定位|PASS|patricia.log · million_visits|
|V22|公共Reader|PASS|prefix.log、config/history/capabilities.log|
|V23|批量原子与版本|PASS|prefix.log · hash_differential、独立订阅和原子页|
|V24|同键合并|PASS|prefix.log · hash_differential、独立订阅和原子页|
|V25|多订阅|PASS|prefix.log · hash_differential、独立订阅和原子页|
|V26|溢出恢复|PASS|prefix.log · hash_differential、独立订阅和原子页|
|V27|RIB差分|PASS|A.diff、B.diff、comparison.log、A.ops、B.ops、changes.log|
|V28|FIB差分|PASS|A.diff、B.diff、comparison.log、A.ops、B.ops、changes.log|
|V29|选路|PASS|comparison.log、config/history/route.log、forwarding.log|
|V30|内核语义|PASS|comparison.log、config/history/route.log、forwarding.log|
|V31|所有权|PASS|comparison.log、config/history/topology.log|
|V32|失败恢复|PASS|comparison.log、config/history/topology.log|
|V33|三路由器双主机|PASS|config/history/topology.log|
|V34|双向流量|PASS|config/history/topology.log|
|V35|静态路由变更|PASS|comparison.log、carrier.log|
|V36|链路恢复|PASS|comparison.log、carrier.log|
|V37|配置回归|PASS|config/ 下 tables、public、shutdown、product、model-10000 和双架构回归|
|V38|启动保存回滚|PASS|config/product.log、conversion.log、history/startup.log|
|V39|Storage对照|PASS|perf/[AB]-{rib,fib}、summary.csv|
|V40|前缀性能|PASS|perf/index-*、patricia.log|
|V41|百万分页|PASS|perf/index-*、patricia.log|
|V42|业务收敛|PASS|perf/*.log、分段 trace|
|V43|CLI并发|PASS|perf/*.log · cli|
|V44|并发锁等待|PASS|perf/concurrent-*、locks-*|
|V45|双模式长稳|PASS|memory-*、network-*、stability.json|
|V46|百次启停|PASS|network-* · restart|
|V47|历史回归|PASS|config/history/results、verify.log、faults.log、nodes.log|
|V48|选配与依赖|PASS|workspace、A.tree、B.tree、config/history/trees、Cargo.lock|
|V49|双架构CI|NOT VERIFIED|code.json 验证迁移实现，final.json 须匹配交付 HEAD|
|V50|工程交付|PASS|docs/reports、evidence/RS-T28、总体架构|
