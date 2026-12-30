# RS-T26 混合稳定性

在双核 ARM64 上使用 Release。每个 Runtime 运行独立进程。首轮与 RS-T23、T24、T25 各两组 600 秒历史长稳及历史回归并发。入口检查补充后，以同一负载复测。下表来自修订 a2c8d93 的复测，记录见 [current.log](evidence/RS-T26/current.log)、[multi.log](evidence/RS-T26/multi.log) 和 [线程跟踪](evidence/RS-T26/threads.log)。

|指标|CurrentThread|MultiThread|
|---|---:|---:|
|最终采样秒|600.025|600.012|
|循环数|8,600,462|4,677,798|
|最终版本|34,401,849|18,711,193|
|冲突次数|8,600,462|4,677,798|
|Apply 故障注入|8,600,462|4,677,798|
|显式 Save 与独立冷启动核对|10,478|11,082|
|容量 1 的 Resync 次数|17,200,924|2,412,623|
|容量 4 的 Resync 次数|0|0|
|用户 / 内核 CPU tick，100 Hz|13,469 / 457|9,056 / 4,381|
|15 秒 / 结束 RSS，KiB|8,432 / 8,544|12,684 / 12,796|
|15 秒 / 结束 PSS，KiB|5,636 / 5,651|9,779 / 11,021|
|最终 FD / 存活 Task|4 / 0|4 / 0|

## 如何检查正确性

每组先准备两个互相冲突的跨表 Candidate。成功提交后由另一个 Task 尝试提交旧值，再完成单表修改、跨表修改、注入 Apply 失败的回滚以及成功的多版本回滚。每轮恰好推进四个版本。独立函数按版本取模重建预期的四个值，分别核对故障后、回滚后的 Running 与每次 Save 返回版本对应的冷启动内容。每轮断言历史容量与变化数，稳定后为 8 条、26 个键次。重启实例拒绝旧 Candidate，历史为空。结束标记再推进一个版本。两个消费者均核对本地缓存与表内容，超时及任务异常会使测试失败。另有屏障测试覆盖并行提交与回滚、写盘与提交的交错。

## 资源与退出

运行期固定多一个测试保存线程，FD 在打开目录及临时文件时短暂增加。首轮 MultiThread 最后采到 5 个线程，复测 CurrentThread 最后采到 3 个线程，各比其初始值多 1。测试已经 join 保存线程。复测另用 tools/t26/threads.py 每 5 ms 观察两个进程的线程 ID，见 threads-map.log 与 threads.log。CurrentThread 从 3 降至 1 再归零，MultiThread 从 5 降至 4、1 再归零。没有持续线程增长。进程内的最后一次采样不能单独证明内核清理时点。

两组运行期 RSS 在预热后保持稳定。PSS 还受共享代码页的并行进程数量影响。没有观测到持续资源增长、死锁或无法收敛的订阅者。测试 CPU 时间受并行编译及低优先级调度影响，不用于估算独占设备吞吐量。首轮记录及六组历史测试保留在证据包。结果限定于本次负载。

## 归档提交的 M2 复查

[2ced7cd 的 ARM64 作业](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52694754618/job/163079766293) 在 M2 forwarding path and external ownership 步骤退出码为 1。[步骤记录](evidence/RS-T26/m2-recheck/arm64.json)与[公开注释](evidence/RS-T26/m2-recheck/annotations.json)未提供具体断言。该提交仅修改验收工具和文档，生产代码、工作流与组网脚本和双架构已通过的 a2c8d93 相同。V53 记录的是 a2c8d93 的完整执行结果。

本地双核 ARM64 连续三次执行以下命令，每次都通过 current 和 2 两个模式。见[三份原始日志](evidence/RS-T26/m2-recheck/local.tar.gz)。未复现失败，原因尚未确定。未修改组网断言或增加自动重试。最终提交的两种架构另行完整执行 CI。

```bash
set -e
mkdir -p target/verification/t26-final
for i in 1 2 3; do
    sudo -n python3 -Bu scripts/m2_accept.py >"target/verification/t26-final/m2-$i.log" 2>&1
    grep 'PASS M2' "target/verification/t26-final/m2-$i.log"
done
```
