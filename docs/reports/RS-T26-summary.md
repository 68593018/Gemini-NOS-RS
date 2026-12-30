# RS-T26 交付摘要

本阶段只在 rs-t26 实现。未合入 main，未开始 RS-T27。正式业务配置路径保持原状。请依据[逐项验收](RS-T26-verification.md)和[已知限制](RS-T26-known-limitations.md)进行架构审核。

## 提交审核建议

**CONDITIONAL READY**。V1–V54 全部通过。CurrentThread 和 MultiThread 分别运行 600.025 和 600.012 秒，最终存活 Task 均为零。四组工作区测试、16 组裁剪、真实组网、旧 Startup 和五种 Runtime 均通过。物理掉电与设备故障未实测。

本地百万行 HashMap 单 Key 关闭历史时，逐笔 Commit 中位数由 280 增至 320 ns，批量摊销由 316 增至 322 ns。两种方法分别增加 14.3% 与 1.9%，不宜据此给出统一开销。启用历史时内部探针测得 Commit 和 Rollback 的 P50 分别为 800 和 920 ns。百万行 Save 与 Startup 总耗时中位数分别为 179.2 和 572.4 ms。并发编辑加提交的最大耗时达 74.4 ms。恢复时保留原实例的进程峰值中位数约 244 MiB。建议审核大表保存时的写入延迟及冷启动内存预算。

## 交付链

1. [审核版本](https://github.com/68593018/Gemini-NOS-RS/commit/6825b0015cd94ca8fb52a2b1b67381f83ebfde8a) 和 [RS-T25 最终验证](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52684113039) 已核实。main 从 65b520b 快进到 6825b00，[main 双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52688827682) 成功后创建分支。见[快进记录](evidence/RS-T26/ff.txt)。
2. [实现 50a13a6](https://github.com/68593018/Gemini-NOS-RS/commit/50a13a60faa6c0af8a12328ec1d0437b43697da0) 提交历史、回滚、冷启动、测试和示例。[双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52690115683) 通过。
3. [修订 a2c8d93](https://github.com/68593018/Gemini-NOS-RS/commit/a2c8d9356af73fd4deca3c97e608c0a575babd2e) 提前拒绝嵌套 Startup，加入公开 API 及批量计时验证。[双架构复测](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52690496090) 通过。归档提交自身的 SHA 和 CI 单独列于交付消息。

## 结果与范围

- [设计](RS-T26-design.md)及[增量历史](RS-T26-history-report.md)说明如何在同一写锁内登记统一版本、真实前后值和订阅变化。超限大事务正常提交并切断历史。
- [Rollback](RS-T26-rollback-report.md) 只提交一次反向增量。百万行合并回滚验证无整表迭代。
- [持久化](RS-T26-persistence-report.md) 说明完整状态、CRC、原子替换及初始化规则。仅显式 Save 落盘。恢复保留文件版本，新实例不继承历史。
- [性能](RS-T26-performance-report.md)给出两种后端、四种规模、订阅扇出、历史容量和本次交替对照。重点关注大表 Save 等待时间和恢复临时内存。
- [可靠性](RS-T26-reliability-report.md)记录两种 Runtime 的混合长稳、故障、资源及订阅收敛。[用法](../user-guide/config-center.md)和[架构](../architecture/config/config-center.md)已更新。

## 复核

从具有完整 Git 历史的 Linux 工作区运行 `scripts/t26.sh check`、`perf`、`pair`、`soak`、`legacy-soak` 和 `regression`。各命令第二参数均为同一证据目录，默认 target/verification/t26。Namespace 回归需要已有的免交互 sudo 和网络工具。回执采集用 `scripts/t26.sh ci 目录 RUN_ID SHA`，需要能读取 Actions 作业日志的 gh，或预先把对应作业的 job-id、raw.csv 和 pair.csv 放入各架构子目录。本次通过 GitHub 连接器获取作业日志，使用同样的 CSV 字段。重新测量时不可用历史结果代替本次执行。

归档复核可执行以下命令。压缩包中包含完整本地历史回归、早期长稳、首轮探针和编译日志。外层日志仅清理行尾空白，对应原件保存在压缩包的 original 目录。

```bash
out=$(mktemp -d)
cp -r docs/reports/evidence/RS-T26/. "$out/"
tar -xzf "$out/legacy.tar.gz" -C "$out"
scripts/t26.sh verify "$out"
python3 tools/t26/report.py "$out"
```
