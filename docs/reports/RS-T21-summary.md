# RS-T21 · Patricia Trie Storage

main 经 GitHub 非强制快进，由 f49286d752faff85ad061a7ecd43b63389b1b2ec 前进到 9d1ad08f0d5cda10511a7b97a774a2003a70fc22。[T20 审核运行](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52637960674) 和 [main 重验](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52642223840) 的 ARM64、x86_64 均成功。随后从 main 创建 rs-t21。[算法提交](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52643760436) 和 [完整测试及工具提交 030e6b13bd9b457b8a6e5650314c5b751a251b8c](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52644492712) 均已通过双架构工作流。最终报告归档提交及同 SHA 的运行号见交付消息。

Data Core 由 1,988 行增至 2,254 行。src/data 物理增量 266 行，其中 mod.rs 导出增加 3 行，patricia.rs 256 行，shared.rs 7 行仅用于测试。扣除测试尾段、两处计数调用和回绕辅助后，生产增量 245 行，含注释及空行。没有新增依赖、业务模型引用或自有 unsafe。保留 RwLock、默认 HashMap、原有版本与通知路径。

- [设计与能力矩阵](RS-T21-patricia-design.md) 说明节点所有权、压缩、分裂及删除。
- [前缀查询](RS-T21-prefix-query-report.md) 与[有序查询](RS-T21-ordered-query-report.md) 说明受限读锁和游标定位。
- [正确性](RS-T21-correctness-report.md) 记录两个地址族各十万次固定种子差分、结构和共享语义。
- [性能](RS-T21-performance-report.md) 与[稳定性](RS-T21-stability-report.md) 记录三后端对照和两组 600 秒运行。
- [V1–V55](RS-T21-verification.md) 提供重放命令与证据映射。[限制](RS-T21-known-limitations.md) 说明接入条件和后续事项。

百万合成主机中，32/128 位 LPM 命中分别约 827/978 ns，Trie 的 PSS 增量均约 183 MiB。64 项有界子页尾部约 1.31/1.51 µs。定位未出现按偏移量扫描，代价是更高的单项内存和基础操作开销。四读者 1024 项页放大写等待，详见性能报告。两个运行时最终存活任务均为零。

代码验收结论为 **READY**。最终交付仍须确认归档提交的双架构 Verify。保留 rs-t21 待正式架构审核，未合入 main，未启动 RS-T22。
