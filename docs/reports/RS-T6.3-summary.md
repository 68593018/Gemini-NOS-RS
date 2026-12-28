# RS-T6.3 稳定性与最终性能验收

**CONDITIONAL READY**。RS-T6 性能专项收尾，固化 b58468c 的实现和本次复测数据，停止开发，等待架构审核。没有发现阻断状态收敛或资源释放的缺陷。限制是部分并发负载吞吐回落、尾延迟增大，短周期热点收益不能泛化。未设定应用延迟预算，本次不承诺生产 SLA。不追加 T6.4，不启动 T7。

## 基线与交付

- [远端核对](evidence/RS-T6.3/baseline.log) 保存了 ls-remote、HEAD、FETCH_HEAD、origin/main，起点均为 `b58468cc6a77cf0edee7f88de131c6a1c3e1807c`。核对前已移出本会话此前的草稿，基线工作区无历史修改。检查远端树、对象完整性、三份 T6.2 报告和证据索引。
- T6.1 归档 021389c → T6.2 的生产变化限于 shared.rs 和 subscription.rs。额外变更为 registration 测试、示例注册、测量脚本、工具和报告。T6.3 在 main 仅归档报告和证据，压力驱动在临时副本运行。未改 API、依赖、Tokio、快照、确认点和溢出机制。
- [稳定性报告](RS-T6.3-stability.md) · [性能报告](RS-T6.3-performance.md) · [原始证据](evidence/RS-T6.3/) · [T6.1](RS-T6.1-performance.md) · [T6.2](RS-T6.2-performance.md)。

## 验收结果

|问题|判断与证据|
|---|---|
|优化是否引入稳定性问题|未观察到。取消、关闭、写锁中毒、注册竞争与版本回绕均通过。20 轮重复共 520 项次，另有双槽错峰失步 80,000 次恢复。Poisoned 要求停止访问，未假设受损表可继续使用|
|长期运行与生命周期|本地 ARM64 两次独立 300 秒，共 4,233,802,809 写、42,297 次退订与恢复，两个快槽终点版本差均为零。两轮首尾 RSS 窗口中位数不变。热点压力另完成 112,401 次并发注册衔接。没有持续退化证据，未覆盖多日运行|
|相对基线的收益|原生配对中不同键四槽的六组写吞吐比中位数为 ARM64 1.057、x86_64 1.350。百万项、16 槽、轮转 16 键、批长 256 为 5.723 和 6.858 倍。首轮共用构建目录导致版本识别不可靠，已排除并从干净构建重跑，详见性能报告|
|非阻断限制|ARM64 十万项混速单条写约下降 11%，四核四快槽的计数版消费 P99 从 62.1 升至 72.1 ms。x86_64 百万项混速批长 64 写 P99.9 从 3.41 升至 3.94 ms。没有丢失最终状态或永久等待证据，不能要求所有模型都加速|

## 回归与追溯

[本地 Verify](evidence/RS-T6.3/verify.log) 通过 11 单元、47 集成、18 文档测试，单独重跑文档不重复计数。[基线 CI](evidence/RS-T6.3/jobs.json)、[证据提交 180feda 的 Verify](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52318902218) 及[双架构步骤](evidence/RS-T6.3/verify-jobs.json)均成功。两台原生 runner 通过同一 scripts/verify.sh 执行 fmt、全目标 check、严格 Clippy、全工作区测试、文档测试、Release 构建及文档构建。最终报告归档另由 [main Verify](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml?query=branch%3Amain) 校验。

性能任务在独立 rs-t6-3-acceptance 分支运行，[作业记录](evidence/RS-T6.3/paired-jobs.json) 对应 eaa0a1e。两版每架构分别 30 组无插桩基准、30 组诊断、4 组 T6.1 口径复测。按架构及版本目录保存所有试次和汇总。主分支日常 CI 未加入性能任务。
