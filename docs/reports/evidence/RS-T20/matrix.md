|编号|内容|状态|证据|
|---|---|---|---|
|V1|快进及基线核实|PASS|baseline.log t19.json main.json|
|V2|BTreeMap 正式实现|PASS|audit.log storage.rs|
|V3|基础增删改查|PASS|targeted.log|
|V4|替换及删除返回值|PASS|targeted.log|
|V5|非 Clone 借用|PASS|targeted.log|
|V6|Range 边界|PASS|btree-release.log|
|V7|Seek|PASS|btree-release.log|
|V8|Next|PASS|btree-release.log|
|V9|删除游标后继续|PASS|btree-release.log|
|V10|空表及异常区间|PASS|targeted.log|
|V11|泛型读写复用|PASS|targeted.log|
|V12|公共 Reader|PASS|targeted.log|
|V13|OrderedReader|PASS|targeted.log|
|V14|不支持能力拒绝|PASS|targeted.log compile.log|
|V15|唯一 Writer|PASS|compile.log|
|V16|两种后端共存|PASS|targeted.log stability.md|
|V17|同规格跨实例隔离|PASS|targeted.log|
|V18|有界分页|PASS|btree-release.log|
|V19|实时弱一致性|PASS|btree-release.log|
|V20|索引定位和借用|PASS|storage.rs btree-release.log performance.md|
|V21|初始重同步|PASS|targeted.log|
|V22|批量及同键合并|PASS|btree-release.log|
|V23|独立订阅|PASS|targeted.log|
|V24|溢出及回绕|PASS|btree-release.log|
|V25|重同步、取消和退出|PASS|targeted.log|
|V26|后端差分|PASS|targeted.log|
|V27|单线程并发|PASS|soak-current.log perf.jsonl|
|V28|多线程并发|PASS|soak-multi.log perf.jsonl|
|V29|基础性能|PASS|performance.md|
|V30|百万项有序查询|PASS|performance.md perf.jsonl|
|V31|公共 Reader 开销|PASS|performance.md|
|V32|HashMap 历史回归|PASS|historical.jsonl compare.sha256|
|V33|CurrentThread 600 秒|PASS|soak-current.log|
|V34|MultiThread 600 秒|PASS|soak-multi.log|
|V35|原有 114 项回归|PASS|audit.log verify.log|
|V36|16 组独立构建与裁剪|PASS|selections.log trees|
|V37|三路由器两主机|PASS|topology.log|
|V38|启动文件及五种 Runtime|PASS|archive.log startup.log runtime-*.log|
|V39|架构边界、依赖及 unsafe|PASS|audit.log metadata.json|
|V40|最终提交双架构 CI|NOT VERIFIED|归档时尚未推送，最终状态见提交后回执|
