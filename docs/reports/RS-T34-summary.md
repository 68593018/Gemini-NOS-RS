# RS-T34 Product 装配简化及业务 Crate 自主初始化

**建议 CONDITIONAL READY，等待正式架构审核。** 39 项 PASS，V33 为 NOT VERIFIED。三组配对中 10K 恢复 161.40 → 159.28 ms，四会话全读期间单条新增可见延迟 1.418 → 1.612 ms（+13.7%）。独立复核未稳定复现，不能排除风险。两种模式各 600 秒及 50 次重启均无残留任务。T31 V32 保持 FAIL。

 [T33 审核](RS-T33-architecture-review.md) · [现状审计](RS-T34-product-audit.md) · [完整源码和图](RS-T34-assembly-design.md) · [初始化与接入示例](RS-T34-business-initialization.md) · [选配](RS-T34-feature-selection.md) · [性能](RS-T34-performance-report.md) · [回归](RS-T34-regression-report.md) · [限制](RS-T34-known-limitations.md) · [V1～V40](RS-T34-verification.md) · [原始证据](evidence/RS-T34) · [复验](../../tools/t34/README.md)

合入后 main 与 T34 基线为 e97b8b8d3b50f893b2dd0ee350bf85244e5e4057。生产实现 3af8a9203cdaab175feb56811529b45d1470c7fb（[双架构 Verify 52922355282](evidence/RS-T34/ci.json)），测试与工具 8e5b4b1。最终归档提交由远端 rs-t34 和对应 Verify 的 head SHA 绑定。未将 T34 合入 main，未启动 T35。

## 实测对照

|指标|A|B|
|---|---:|---:|
|Product 生产源码行|437|409|
|其中 product.rs|275|247|
|三业务准备和显式连接行|37|18|
|Product 直接调用底层建表 API 数|1|0|
|连同调用业务建表工厂的表数|3|0|
|Product 选择 Storage 数，含隐式默认|1|0|
|Product 选择 RIB/FIB Storage 数|0|0|
|Product 经手业务 WriteHandle 数|3|0|
|直接命名的表规格及应用明细类型|2|0|
|跨 Crate 访问的 Rust 私有类型|0|0|
|三业务 lib.rs 公共函数及方法|38|43|
|Workspace 成员|11|11|
|本次新增 Crate、公共架构机制|0、0|0、0|
|ARM64 Release nos-router 字节|5,012,680|4,946,648|

[audit.py](../../tools/t34/audit.py) 取三个生产文件首个测试模块之前的物理行，含注释、内部空行，去尾空白。装配区间从初始 version 后第一个 let 元组到 epoch 之前。两项实现细节指 InterfaceTable 与 forwarding::Application，均为原先公开的类型，区分于必要的 Manager、Query、Input、Sync 等连接或生命周期类型。方法按三个 lib.rs 的 pub fn、pub async fn 声明数计，去掉 test_support，不含独立 CLI 子模块。另有两处错误枚举各增加一个变体。字节数对同参数独立产品构建计量，详见 raw/audit、binaries。

## 审核问题逐项答复

1. Product 负责成对创建或传递三个读写对，指定订阅容量并展开 FIB 应用明细。它不需要这些权限和知识。
2. Interface 收回建表及配置订阅。Route 收回配置订阅、RIB 工厂调用及输入容量。Forwarding 收回 FIB 工厂调用、输入容量与确认条件。算法和配置注册原已归业务。
3. Product 不再直接创建运行表，也不调用建表工厂。
4. RIB、FIB 选型在两版中均由业务独立决定。
5. Product 无业务写者。原来也只在准备期间短暂持有。
6. 两个 Input 通过 watch 显式传递 reader 和状态。没有字符串查找。
7. 业务准备和连接减少 19 行，整个 Product 减少 28 行。产物减少 66,032 字节。
8. 变更分布于三个业务的原实现文件，未转移到公共装配包。
9. 新增三个 prepare、Interface 的 reader 和 Forwarding 的 confirmed_rows，产品各有实际调用。低层构造函数保留兼容性。
10. 新业务需自行提供模型、配置注册、私有存储、输入、查询、CLI 和运行逻辑。Product 选择依赖并连接任务，Management 显式注册，另更新工作区和测试。
11. 沿用固定 Router 和按库、管理域裁剪的能力，没有提供新的 Router SKU。
12. 继续先统一恢复，再准备、绑定、启动和逆序停止。故障注入与实际产品验证范围见回归报告。
13. 没有新注册机制、统一生命周期、调度或消息框架。
14. Product 仍显式维护四个任务、两条 watch 和初始版本观测，新增业务要同步维护启动、退出和故障监控。就绪观测存在多次读取窗口及超时，T31 V32 继续保留 FAIL。
