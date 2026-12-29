# RS-T20 · BTreeMap Storage 交付摘要

**代码与本机验收结论为 READY，正式交付还需最终提交双架构 CI 通过。** 本次验证了第二种生产后端可直接复用现有 Data Core，未迁移业务表。RS-T19 V46 的专项性能问题仍保留。

- main 基线为 f49286d752faff85ad061a7ecd43b63389b1b2ec。RS-T19 已按授权从 5b8bb7f 快进合入，[main 双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52634362784) 成功。
- rs-t20 代码提交为 [870b66a784082e07386eea6a7dbeb733de241900](https://github.com/68593018/Gemini-NOS-RS/commit/870b66a784082e07386eea6a7dbeb733de241900)，[52635861034](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52635861034) 的 ARM64 与 x86_64 完整作业均通过。归档提交可用下方命令解析，最终 SHA 和对应 Run ID 随推送后生成的交付回执提供。
- [生产变更](RS-T20-storage-report.md)在 storage.rs 追加 37 行并修改 1 行导入。直接实现 Storage 和 OrderedStorage。未修改共享内核、公共接口、依赖或业务，未引入 unsafe，无新增架构裁决。
- [回归](RS-T20-verification.md)按名称保留全部 114 项。新增 8 项集成测试和 1 项回绕测试。Debug 和 Release 的默认及全功能组合各通过 123 项。16 组裁剪、真实三路由器两主机、双向 Ping、TCP、UDP、外部路由所有权、Startup 和五种 Runtime 通过。
- [性能](RS-T20-performance-report.md)百万项随机点查 HashMap/BTreeMap 分别为 146.14/254.21 ns。公共 64 项首尾页为 460.26/479.66 ns。原有 HashMap 测量程序字节一致，追加复测未发现稳定回退。
- [稳定性](RS-T20-stability-report.md)两种 Runtime 各 600 秒，合计 898.63 万批。版本与订阅一致，退出前 Task 为 0。大页并发对写等待尾延迟的影响及后续专项见[已知限制](RS-T20-known-limitations.md)。

```sh
git log -1 --format=%H --diff-filter=A rs-t20 -- docs/reports/RS-T20-summary.md
```

待架构审核。未合入 main，未启动 RS-T21。
