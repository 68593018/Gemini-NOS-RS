# RS-T19 · Data Core 多 Storage 接口及公共表访问

## 交付范围

实仓 68593018/Gemini-NOS-RS 的 main 从 b1b9607533990d139d96be11f864a15f2836ad94 快进至已审核的 RS-T18 提交 5b8bb7f74e5229e4d8202c670c6c89ee869c13f3。原型分支 e653d896997b6a36e86ce02c6fb2d4f67d3c6877 保持独立。确认 main 双架构 CI 通过后建立 rs-t19。生产代码和集成测试提交 316482e81a780845a965445c2746013b189865b2。

[目录图](RS-T19-public-table-directory.md)与[句柄关系图及 API](RS-T19-reader-subscription.md)说明了初始化检查、读写权限和订阅的边界。每实例独立的 Tables 在启动前检查所有依赖，消费者取得不含具体后端参数的能力视图。数据访问继续使用原表及 RwLock。保留业务显式装配，不改变业务算法。无新增架构裁决。

- L2 已在接口层闭环。OrderedReader 和 PrefixReader 可通过不同后端类型访问同一类能力。详见[扩展指南](RS-T19-storage-interface.md)。
- L3 已用生产批量写入、双订阅差分、版本回绕及并发重同步验证。详见[兼容性](RS-T19-compatibility-report.md)。
- L4 的绝对耗时、相对开销和测量范围见[ARM64 报告](RS-T19-performance-report.md)。综合性能验收保留至 RS-T22。L1 和 L5 仍留待 RS-T35。

[验收矩阵](RS-T19-verification.md)列出 V1～V50。为避免提交哈希自引用，归档提交可用下列命令解析，最终 SHA 及其双架构作业写入随附的交付回执。

```sh
git log -1 --format=%H --diff-filter=A rs-t19 -- docs/reports/RS-T19-summary.md
```

分支待正式架构审核，未合入 main，未启动 RS-T20。

## 结论

**CONDITIONAL READY**。原 102 项和新增 12 项均通过，两个 Runtime 各完成 600 秒，未发现数据一致性、生命周期或隔离故障。V46 保留条件。1K 公共借用比本次泛型多 9.26 ns（32.0%），32 项重同步也有逐行间接调用成本。并发尾延迟和跨程序批量通知差异需在 RS-T22 继续测量。现有业务未切换路径，不以本次结果认定性能等价。
