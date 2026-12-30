# RS-T29 验收矩阵

正式审核 **CONDITIONAL READY**。在原交付干净检出 7eee16ea89664bde3ec6beea6252bd94f951bf63 复核 [双架构回执](evidence/RS-T30/final.json)、[合入前远端](evidence/RS-T30/remote)、[复算矩阵](evidence/RS-T30/matrix) 后快进 main。见[合入后远端](evidence/RS-T30/after)和 [main CI](evidence/RS-T30/merged.json)。V2 未获正式编号原文前保持 NOT VERIFIED。

|编号|内容|结论|证据|
|---|---|---|---|
|V1|合入|PASS|refs、after、merge、t28.json、main.json|
|V2|历史限制|NOT VERIFIED|限制原文保留，CFG-L1～CFG-L8 正式逐号对照待核|
|V3|规划|PASS|roadmap.md 及修改前审计|
|V4|基线归档|PASS|cb9d1a2、baseline.tar.gz|
|V5|DataCore|PASS|crates/platform/src/data 与 main 无差异|
|V6|Patricia|PASS|crates/platform/src/data/patricia.rs 与 main 无差异|
|V7|ConfigCenter|PASS|crates/platform/src/config 与 main 无差异|
|V8|Forwarding|PASS|crates/router/forwarding 与 main 无差异|
|V9|Product|PASS|products 与 main 无差异|
|V10|新增|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V11|删除|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V12|修改|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V13|多候选|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V14|备选|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V15|不可达|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V16|批量去重|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V17|无变化|PASS|逐批重放 1～11、随机配置、溢出及原版记录|
|V18|接口状态|PASS|重放 6～15、接口随机变化及 diff.log|
|V19|地址|PASS|重放 6～15、接口随机变化及 diff.log|
|V20|删除重建|PASS|重放 6～15、接口随机变化及 diff.log|
|V21|直连|PASS|重放 6～15、接口随机变化及 diff.log|
|V22|不扫描|PASS|所有规模和轮次 full、prefixes、compared 及 publish_delta 源码|
|V23|不复制|PASS|所有规模和轮次 full、prefixes、compared 及 publish_delta 源码|
|V24|发布|PASS|全量和增量逐批日志、512 批、14 个 M2 检查点|
|V25|版本|PASS|全量和增量逐批日志、512 批、14 个 M2 检查点|
|V26|Resync|PASS|2049 键配置溢出、慢订阅者、接口积压|
|V27|Startup|PASS|product.log、startup.log|
|V28|逐批差分|PASS|全量和增量逐批日志、512 批、14 个 M2 检查点|
|V29|随机差分|PASS|全量和增量逐批日志、512 批、14 个 M2 检查点|
|V30|内存|PASS|perf/*-mem-*、stats.csv|
|V31|产品|PASS|Linux 10K、四会话 mixed、stats.csv|
|V32|计算目标|PASS|万路由三项计算加比较中位数降低至少 80%|
|V33|批量性能|PASS|内存正常批量、Linux 256 键容量及超限恢复|
|V34|CLI|PASS|Linux 10K、四会话 mixed、stats.csv|
|V35|资源|PASS|perf/*-mem-*、stats.csv|
|V36|冷启动|PASS|perf/*-cold-*，每版 20 次|
|V37|恢复次数|PASS|perf/*-cold-*，每版 20 次|
|V38|运行模式|PASS|runtime-*.log|
|V39|长稳|PASS|soak-current、soak-2、nos_lab.stop|
|V40|百次启停|PASS|soak-current、soak-2、nos_lab.stop|
|V41|退出任务|PASS|soak-current、soak-2、nos_lab.stop|
|V42|M2|PASS|topology.log 及两个版本的 diff|
|V43|所有权|PASS|topology.log 及两个版本的 diff|
|V44|历史回归|PASS|regression、21 组历史回归、prefix28|
|V45|ARM64|PASS|ubuntu-24.04-arm final.json|
|V46|x86_64|PASS|ubuntu-24.04 final.json|
|V47|文档|PASS|总体架构和专题报告|
|V48|可复算|PASS|SHA256SUMS、解包后 report.py 复算|
|V49|远端核对|PASS|remote 与 final.json 须匹配交付 HEAD|
|V50|边界|PASS|交付检出干净，核对边界和依赖|
