|编号|验证|结果|证据|
|---|---|---|---|
|V1|RS-T16 与生产完整性|PASS|[baseline.log](baseline.log)|
|V2|独立工作区|PASS|[workspace.log](workspace.log)|
|V3|Edge 装配|PASS|[build.log](build.log) [process.jsonl](process.jsonl)|
|V4|Full 装配|PASS|[build.log](build.log) [process.jsonl](process.jsonl)|
|V5|清单增删|PASS|[build.log](build.log)|
|V6|裁剪|PASS|[build.log](build.log)|
|V7|可选依赖与特性|PASS|[build.log](build.log)|
|V8|别名|PASS|[build.log](build.log)|
|V9|Workspace 依赖|PASS|[build.log](build.log)|
|V10|目标平台条件|PASS|[workspace.log](workspace.log) [build.log](build.log)|
|V11|传递边界|PASS|[build.log](build.log)|
|V12|重复 links 与非法元数据|PASS|[build.log](build.log)|
|V13|确定性与增量|PASS|[build.log](build.log)|
|V14|离线、Release、ThinLTO|PASS|[build.log](build.log)|
|V15|构建工具运行期零依赖|PASS|[build.log](build.log)|
|V16|强类型访问|PASS|[workspace.log](workspace.log)|
|V17|重复表|PASS|[workspace.log](workspace.log)|
|V18|缺失表|PASS|[workspace.log](workspace.log)|
|V19|同名异型|PASS|[workspace.log](workspace.log)|
|V20|能力不匹配|PASS|[workspace.log](workspace.log)|
|V21|实例隔离|PASS|[workspace.log](workspace.log)|
|V22|冻结与生命周期|PASS|[workspace.log](workspace.log)|
|V23|唯一写与只读|PASS|[workspace.log](workspace.log)|
|V24|私有数据|PASS|[workspace.log](workspace.log)|
|V25|不可 Clone 的借用读取|PASS|[workspace.log](workspace.log)|
|V26|Basic 与 Ordered|PASS|[workspace.log](workspace.log)|
|V27|删除游标后分页|PASS|[workspace.log](workspace.log)|
|V28|增量、溢出、Resync|PASS|[workspace.log](workspace.log)|
|V29|取消与关闭|PASS|[workspace.log](workspace.log)|
|V30|Init 和 Prepare 清理|PASS|[workspace.log](workspace.log) [build.log](build.log) [process.jsonl](process.jsonl)|
|V31|部分 Start 清理|PASS|[process.jsonl](process.jsonl)|
|V32|提前退出、错误与 Panic|PASS|[process.jsonl](process.jsonl) [stop.jsonl](stop.jsonl)|
|V33|停止顺序、信号、超时、Abort 和外部强杀|PASS|[process.jsonl](process.jsonl) [stop.jsonl](stop.jsonl)|
|V34|单线程、多线程|PASS|[process.jsonl](process.jsonl) [performance.log](performance.log)|
|V35|性能与资源|PASS|[process.jsonl](process.jsonl) [performance.log](performance.log) [三组对照](compare.csv) [资源开销](bench.csv) [多核](parallel.log)|
|V36|重复启停和持续运行|PASS|[process.jsonl](process.jsonl) [soak.jsonl](soak.jsonl) [统计](summary.log)|
|V37|生产回归及本次双架构 CI|NOT VERIFIED|[regression.log](regression.log) CI NOT VERIFIED|
