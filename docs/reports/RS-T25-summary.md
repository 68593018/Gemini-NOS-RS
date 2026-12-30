# RS-T25 交付摘要

建议 READY，等待正式架构审核。提交仅在 rs-t25。没有将本阶段合入 main，没有启动 RS-T26。

## 基线与交付链

- [RS-T24 审核提交](https://github.com/68593018/Gemini-NOS-RS/commit/65b520b46460ae761715fa8d3c68af0aec776920) 与[最终 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52668575102) 已核实。远端 main 从 fdab5ba 快进至 65b520b。[main 双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52679150426) 通过后创建分支。见[操作记录](evidence/RS-T25/ff.txt)。
- [实现 00a608a](https://github.com/68593018/Gemini-NOS-RS/commit/00a608a39e3d1cd50c0d5e90061dc458a34f0978) 增加配置订阅、示例、测试和指南。[验证扩展 ce219f7](https://github.com/68593018/Gemini-NOS-RS/commit/ce219f716a9d4c14c82501ce968255805191729b) 增加编译隔离、跨实例消费延迟与交替测量。[双架构 Verify](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52680715656) 通过。[首轮回执](evidence/RS-T25/ce219f7.json) 已归档。
- [独立对照 2c10a6d](https://github.com/68593018/Gemini-NOS-RS/commit/2c10a6d7e44911adfe4db53cfa9b4d251f6d2a34) 统一了 Operational 对照程序。[双架构重测](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52682482316) 已通过，见[作业回执](evidence/RS-T25/rs-t25.json)。报告归档提交自身的 SHA 和独立 CI 在交付消息中列出。

## 结果

成功事务在统一版本推进后登记各表有效 Key，释放实例锁后唤醒。订阅独立去重和溢出，支持一致全量同步。复用 Data Core 只读能力及更新类型，未改动公共契约。故障与正常关闭均能结束异步等待。单键百万行测试未扫描 Running，4 个订阅时登记均值的三轮中位数为 326 ns。两项 600 秒长稳的四个消费者均与最终状态一致，存活任务归零。

[设计](RS-T25-design.md) · [接口与用例](RS-T25-subscription-report.md) · [性能](RS-T25-performance-report.md) · [可靠性](RS-T25-reliability-report.md) · [V1–V46](RS-T25-verification.md) · [限制](RS-T25-known-limitations.md) · [原始证据](evidence/RS-T25/)

## 复核

在包含历史提交的 Linux 工作区运行 `scripts/t25.sh check`、`perf`、`latency`、`pair`、`soak`、`regression`，每个子命令的第二参数可指定同一输出目录。真实网络回归需要现有的免交互 sudo、namespace 和配套工具。对照期间避免同时编译。此次回归与长稳并行，最终基线测量单独进行。

归档复核运行 `scripts/t25.sh verify docs/reports/evidence/RS-T25`。验收索引依赖同一轮产生的测试和外部 GitHub 回执。历史长稳另执行 scripts/t23.sh soak 和 scripts/t24.sh soak，证据分别存入 t23、t24 子目录。重新采集时用 `python3 tools/t23/ci.py RUN BRANCH SHA` 获取对应分支的 JSON，保留真实快进记录。CI 原始 CSV 来自 Verify 作业的 RS-T25 subscription probes 步骤，按 runner 区分。统计由 `python3 tools/t25/stats.py DIR` 与 `python3 tools/t25/resources.py DIR` 生成。
