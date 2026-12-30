# RS-T27 自动验收矩阵

命令列为 scripts/t27.sh 的子命令。原始记录见 [证据目录](evidence/RS-T27/)，解包方法见[交付摘要](RS-T27-summary.md)。版本回执与归档后分支最终 CI 分开核实。

|编号|验收项|命令|结果|原始证据|
|---|---|---|---|---|
|V1|已审核快进|git merge --ff-only + ls-remote|PASS|merge.log, refs, base.json|
|V2|main双架构|ci|PASS|main.json|
|V3|迁移前基线|baseline|PASS|before/ + baseline.log|
|V4|接口表|check + product|PASS|network/interface + product.log|
|V5|静态路由表|check + product|PASS|router/route + product.log|
|V6|业务选存储|verify|PASS|Interface / Route register_config|
|V7|Platform边界|check|PASS|workspace|
|V8|产品装配|verify|PASS|products/router/src/product.rs|
|V9|唯一写者|check + verify|PASS|api.log, Management|
|V10|无双写|verify|PASS|production sources|
|V11|接口编辑|check · product.py|PASS|product.log|
|V12|路由编辑|check · product.py|PASS|product.log|
|V13|独立候选|check · product.py|PASS|product.log|
|V14|取消与断线|check + perf|PASS|product.log, sessions.log|
|V15|不同键并发|check · product.py|PASS|product.log|
|V16|同键冲突|check · product.py|PASS|product.log|
|V17|保留重试|check · product.py|PASS|product.log|
|V18|跨表提交|check · product.py|PASS|product.log|
|V19|配置校验|check|PASS|tables.log, public.log|
|V20|接口初始同步|check + topology|PASS|product.log, m2-1.log|
|V21|路由初始同步|check + topology|PASS|product.log, m2-1.log|
|V22|增量消费|check + soak|PASS|tables.log, soak-*.log|
|V23|合并与删除|check · product.py|PASS|product.log|
|V24|溢出恢复|check + soak|PASS|tables.log, soak-*.log|
|V25|失败恢复|check · product.py|PASS|product.log|
|V26|关闭与重建|check + regression|PASS|public.log, history/route.log, history/interface.log|
|V27|历史配置|check + perf|PASS|tables.log, model-1000.csv|
|V28|淘汰边界|check + perf|PASS|tables.log, model-1000.csv|
|V29|单版回滚|check|PASS|public.log|
|V30|多版回滚|check · product.py|PASS|product.log|
|V31|业务恢复|check · product.py|PASS|product.log|
|V32|保存与退出|check|PASS|shutdown.log|
|V33|并发保存|check + perf|PASS|tables.log, sessions.log|
|V34|故障隔离|check|PASS|tables.log, product.log|
|V35|旧格式转换|check + regression|PASS|conversion.log, history/startup.log, history/archive.log|
|V36|语义核对|check + regression|PASS|conversion.log, history/startup.log, history/archive.log|
|V37|原件保护|check + regression|PASS|conversion.log, history/startup.log, history/archive.log|
|V38|冷启动|check · product.py|PASS|product.log|
|V39|未保存丢弃|check · product.py|PASS|product.log|
|V40|损坏拒绝|check + regression|PASS|tables.log, history/router.log|
|V41|旧机制清理|verify|PASS|production sources|
|V42|测试映射|check + verify|PASS|RS-T27-migration-report.md, public.log|
|V43|百万Begin|check|PASS|complexity.log, tables.log|
|V44|单键提交|check + perf + pair|PASS|complexity.log, model-*.csv, paired.csv|
|V45|通知与回滚|check + perf + pair|PASS|complexity.log, model-*.csv, paired.csv|
|V46|持久化与资源|perf + trace|PASS|model-*.csv, lab.log, trace.log|
|V47|多会话|perf|PASS|sessions.log|
|V48|真实流量|regression + topology|PASS|history/router.log, history/management.log, m2-1.log|
|V49|业务与链路恢复|regression + topology|PASS|history/router.log, history/management.log, m2-1.log|
|V50|路由所有权|regression + topology|PASS|history/router.log, history/management.log, m2-1.log|
|V51|五种运行模式|regression|PASS|history/runtime-*.log|
|V52|五次M2|topology|PASS|m2-1.log … m2-5.log|
|V53|单线程长稳|soak · current|PASS|soak-current.log|
|V54|多线程长稳|soak · 2|PASS|soak-2.log|
|V55|DataCore回归|regression|PASS|history/nodes.log, faults.log, public-release.log|
|V56|配置回归|check + legacy-soak + legacy-perf|PASS|tables.log, public.log, t23 … t26|
|V57|M0至M2|regression|PASS|history/results, verify.log|
|V58|选配构建|regression|PASS|history/selections.log, trees|
|V59|双架构|ci|PASS|final.json|
|V60|专项交付|verify|PASS|reports, architecture, user-guide|
