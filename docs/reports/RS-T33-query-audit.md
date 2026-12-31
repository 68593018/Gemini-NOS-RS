# RS-T33 查询审计

审计版本 e11e651ec8e7b213869846d32796c2a835fda515。先保存两份 release 程序，以 [baseline.py](../../tools/t33/baseline.py) 调用 T28 的 Linux 组网脚本，在改动前完成 1K、10K 试跑。原始数据为证据包中的 base-build、baseline。10K 单会话完整请求中位数 RIB 16.81 ms、FIB 21.93 ms。正式多轮 A/B 见[性能报告](RS-T33-performance-report.md)。

|路径|原有行为及代价|本次处理|
|---|---|---|
|platform/data/reader.rs 与 patricia.rs|OrderedReader::page 把上次键合并入范围下界，range 仅持一把读锁。walk 根据压缩边定位，暂存未访问的右侧子树。返回实际数量及最后访问的键，整页不保证后面有数据|直接复用。业务多探测一个键|
|Route 与 Forwarding 的 Query::get|with_entry 只复制命中对象，指定前缀按精确键查询|保留，命令和输出不变|
|两个 Query::all|无界范围、NonZeroUsize::MAX、读锁内复制每行及接口名。持锁随表长增加|兼容直接 API，完整 CLI 不再调用|
|两个业务 cli.rs|业务报告和表分开读取，锁外逐行格式化和 join。整表 Vec、行文本和结果字符串占用随行数变化|单页复制、单页格式化，首批包含状态，后续检查可用性|
|Route candidates、Forwarding status 等|statics 克隆决策树。Forwarding Report 克隆共享的 Arc，持有期间更新可能触发写时复制，输出还要遍历应用、撤销结果|纳入对照并保留限制，未扩大改造范围|
|management/session.rs 和 transport.rs|一次请求返回单帧，完整字符串及 JSON 序列化缓冲。输出文本超过 4 MiB 被拒绝，响应帧上限 8 MiB。慢读者等待写入期间占用完整响应，此时表锁已经释放|复用长度帧、超时、会话和关闭机制。续帧写完才取下一页|
|nos-cli|exchange 等到完整 JSON 解码后一次显示|逐帧打印并刷新，最后一帧确认结果|
|并发|每连接原 JoinSet 内一个会话，单连接顺序执行，最多 16 连接。四读者可同时保留四套结果，影响写锁等待|按页让出执行权，无新任务池|

审计时没有发现重构 Storage、运行时、产品装配或已有声明式语法的必要。服务器的写超时只能限制一次写入，慢速但持续取得进展的连接仍可占用一个会话。
