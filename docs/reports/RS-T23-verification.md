# RS-T23 自动验收

[RS-T22](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52654642174)、[main](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52659487326) 与 [rs-t23 代码 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52661404781) 已按分支、SHA、原生作业核对。
代码版本 `140e5ad848496992225bf89944023b6e86dc43b8`。最终报告提交的独立 Run 由交付消息给出。
原始记录在 [evidence/RS-T23](evidence/RS-T23/)，包括 CI 作业与步骤回执。
两个本机 Release 稳定性进程并行运行，分别在约 150 秒的四阶段使用 1、4、16、32 个并发编辑者。
受控更新线程每次只修改 Ports 第一项，结束核对全部 1000 键、版本及隔离实例。
CPU 以单核 100% 计，内存、线程及 FD 范围排除启动瞬间。退出前采集 Tokio 存活任务。

|Runtime|秒|创建|有效编辑|取消|平均 CPU|RSS KiB|PSS KiB|线程|FD|最终 Task|
|---|---|---|---|---|---|---|---|---|---|---|
|current|600.02|689439552|2068318656|689439552|82.6%|7436–7564|5127–5899|2–3|4–4|0|
|multi|600.004|738969024|2216907072|738969024|97.5%|11684–11812|9274–9364|4–5|4–4|0|

|编号|验收项|结果|证据或测试名|
|---|---|---|---|
|V1|基线及快进|PASS|ff.txt / t22.json / main.json|
|V2|旧源码与性能|PASS|base.txt / legacy.csv|
|V3|强类型表|PASS|doc.log / tests.log|
|V4|HashMap|PASS|merge_overlay_cancel|
|V5|BTreeMap|PASS|merge_overlay_cancel|
|V6|多表共存|PASS|merge_overlay_cancel|
|V7|注册冻结|PASS|registration_and_validation / doc.log|
|V8|重复及类型错误|PASS|registration_and_validation / doc.log|
|V9|写权限隔离|PASS|registration_and_validation / doc.log|
|V10|跨实例|PASS|registration_and_validation / doc.log|
|V11|Begin零复制|PASS|bounded_work|
|V12|Begin零扫描|PASS|bounded_work|
|V13|新增|PASS|merge_overlay_cancel|
|V14|修改|PASS|merge_overlay_cancel|
|V15|删除|PASS|merge_overlay_cancel|
|V16|首次原值|PASS|live_fallback_and_recapture|
|V17|最终目标|PASS|live_fallback_and_recapture|
|V18|同键合并|PASS|merge_overlay_cancel|
|V19|无效消除|PASS|merge_overlay_cancel|
|V20|新增修改读取|PASS|merge_overlay_cancel|
|V21|删除过滤|PASS|merge_overlay_cancel|
|V22|读当前值|PASS|live_fallback_and_recapture|
|V23|已编辑项隔离|PASS|live_fallback_and_recapture|
|V24|多Candidate|PASS|merge_overlay_cancel|
|V25|取消及Drop|PASS|owned_values_released_on_revert_cancel_and_drop|
|V26|非法输入|PASS|registration_and_validation|
|V27|百万Begin|PASS|perf.csv / bounded_work|
|V28|百万单键|PASS|perf.csv / bounded_work|
|V29|增量规模|PASS|perf.csv / bounded_work|
|V30|内存复杂度|PASS|memory.csv / 引用计数|
|V31|并发|PASS|current.log / multi.log|
|V32|高频取消|PASS|current.log / multi.log|
|V33|CurrentThread600秒|PASS|current.log / multi.log|
|V34|MultiThread600秒|PASS|current.log / multi.log|
|V35|工作区及DataCore回归|PASS|code.json 作业步骤|
|V36|M2组网与Startup|PASS|topology.log / startup.log / code.json|
|V37|架构与范围|PASS|verify.py / check-workspace.py|
|V38|双架构CI|PASS|code.json|
|V39|后续事务边界|PASS|design.md 事务边界与公开入口检查|
|V40|交付完整性|PASS|verify.py 文件与样本核对|

## 复现

在仓库根目录依次执行 scripts/t23.sh check、perf、soak、regression，各命令的第二参数指定输出目录。
基线脚本 baseline 需在基线工作树中携带 tools/t23/{standalone,legacy}.rs 和 scripts/t23.sh。
CI 回执由 python3 tools/t23/ci.py RUN BRANCH SHA 输出。性能报告由 python3 tools/t23/report.py docs/reports/evidence/RS-T23 生成。
python3 tools/t23/verify.py 验证已归档证据并输出本表。V37、V39 的自动化部分覆盖文件范围和接口，设计语义另经源码审阅。
