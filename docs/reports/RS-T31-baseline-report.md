# RS-T31 基线

[RS-T30 审核](RS-T30-architecture-review.md)及[原始回执](evidence/RS-T30/closure)记录了从 7eee16ea89664bde3ec6beea6252bd94f951bf63 到 53344841b1c8fcada1c968bb147e45391089d7d6 的快进。交付 Verify 52861325572、合入后 Verify 52868073660 各有两个成功作业。以合入后提交为 A，rs-t31 从该点创建。4f62a42 只归档审核。V2 未验证，V55、V56 已按原提交复算。

## 对照口径

- A 版在生产改动前构建，B 版使用 4b839e3。两者使用相同 Cargo.lock、stable release、当前线程、同一套 interface-check 计时入口。独立 network namespace 内创建 10、100、500、1000 个 dummy，另有 lo。注册配置、实际写入、订阅和发布均走真实实现，不扩大产品上限。
- 开始于 ConfigCenter.commit 调用前，结束于观察者见对应版本 Ready 且 d0 Applied。单线程下随后逐项核验实际表内容。外部 MTU 样本含启动 ip 的开销。noop 被配置中心拦截。init 是首次提交全部键，不与单键混算。跟踪和无跟踪数据分开。
- 冷启动与通知丢失使用原 interface-test 和 product 测试。A10.log、A100.log、A500.log、A1000.log 记录修改前探索。A100 首次遇到恢复次数非零导致探针断言退出，保留原日志，正式版显式记录次数。正式数据在 traceA*.log、A-*.csv 及对应 .log。
- b49b527 为首轮实现，first/、diff-first、diff-timeout 与首轮 soak-* 仅留作定位。最后一轮基于 4b839e3，最终长稳在 final/。buildB 末尾的复制遇到正在运行的旧二进制，已使用同目录原子换名，builds 记录新文件与 release 产物的相同校验值。

见[原始证据](evidence/RS-T31)、[结构](evidence/RS-T31/structure.csv)与[测量](RS-T31-performance-report.md)。历史 0.217、0.306、0.206 ms 及 400 ns 是 RS-T30 历史样本，本轮重新统计。

补充构建说明：初次独立决策插桩构建 A 后，解包 B 保留了旧时间戳，Cargo 复用旧 Platform 产物导致缺少接口方法，见 delta-build-first。重建时显式更新临时源码时间戳，delta-build 两版重新编译均成功。失败构建未用于统计。首轮并行负载数据见 loaded/，最终统计取根目录样本。
