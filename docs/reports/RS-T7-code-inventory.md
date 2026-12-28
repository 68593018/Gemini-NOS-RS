# RS-T7 代码规模与工程质量

审计对象为 `42ded814f63862f20e80f4589f4d3b996e87322e` 的受控源码。Workspace 仅一个 crate，`nos-platform 0.1.0`，edition 2024，resolver 3。复核见[逐文件统计与接口定位](evidence/RS-T7/count.log)、[统计程序](evidence/RS-T7/count.py)、[Cargo 依赖树](evidence/RS-T7/workspace.log)及 [rustdoc 文件索引](evidence/RS-T7/rustdoc.log)。

## 代码行数

沿用 scripts/platform-lines.py 的非空行口径。属性、括号计入代码，独立注释分列，行尾注释不另计。文档代码围栏内有效示例单列。库中测试模块位于文件末尾。按该版本源码标记的 cfg 范围拆出仅在测试或测量时使用的行，区间见 count.log 的 DIAGNOSTICS。此细分仅适用于本版。

|范围|历史生产口径|其中条件诊断|默认库源码|单元|文档示例|独立注释|
|---|---:|---:|---:|---:|---:|---:|
|lib.rs|3|0|3|15|1|5|
|data/mod.rs|114|34|80|0|38|47|
|data/storage.rs|36|0|36|0|0|13|
|data/shared.rs|241|22|219|163|39|58|
|data/subscription.rs|302|27|275|46|14|31|
|config/mod.rs|130|0|130|0|10|22|
|config/persistence.rs|145|0|145|240|0|7|
|合计|971|83|888|464|102|183|

另有集成测试 1,637 行。crate 的 src 与 tests 注释合计 194 行，受控生成源码 0 行。编译输出、宏展开、target、历史证据内附带的脚本与测试副本不纳入工程源码。工具侧 tools 下 Rust 示例 1,853 行，scripts 下 Shell/Python 624 行（含 verify.sh 37 行），CI 工作流 24 行。三者独立注释合计 35 行，Python 文件头说明按注释处理。

## 公共接口

默认特性下按公开声明计，`pub use` 重导出只算定义一次，包含关联函数。排除标准 trait 实现、派生项、枚举内部字段及条件编译的 metrics。枚举变体单列。模块归属以公开路径为准。

|模块|子模块|常量|结构体|枚举|trait|自由函数及固有方法|trait 成员|小计|另计变体|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|根|2|1|0|0|0|0|0|3|0|
|data|0|0|5|5|2|28|12|52|17|
|config|0|0|4|2|1|13|2|22|12|
|合计|2|1|9|7|3|41|14|77|29|

共 77 项声明，若含变体则为 106 项。可调用接口共 49 个，含 8 个 trait 方法。其余 trait 成员是 5 个关联类型和 1 个关联常量。data 覆盖建表、Storage、读写授权、批量操作、变化集合与错误。config 覆盖 Validate、版本快照、候选事务、订阅、持久化与错误。两个 Subscription 归属不同模块。

## 依赖、风险点与产物

- 按包名和版本去重，默认生产直接 3 个（serde 1.0.230、serde_json 1.0.157、tokio 1.55.1），间接 5 个（serde_core、itoa、memchr、zmij、pin-project-lite）。开发特性使 serde_derive、proc-macro2、quote、syn、unicode-ident 进入图，锁文件共 13 个第三方包，直接 3、间接 10。dev 复用 serde、tokio，没有新增直接包。Tokio 运行时及 time 只在开发目标启用。
- workspace 禁止 unsafe，crate 继承约束。受控 crate 及工具 Rust 源码未发现 unsafe。此结论不涵盖外部依赖的内部实现。
- 库中显式 panic! 为 0。persistence.rs 第 57、61 行两次 unwrap 用于定长切片转换，先检查至少 16 字节，移除 4 字节尾部后仍足够。第 154 行 unreachable! 是无界临时文件编号循环后的控制流标记。subscription.rs 第 66 行唯一 expect 在写入期间遇到已中毒的槽锁时停止发布，避免继续暴露不完整状态。嵌入模型的 Hash、Eq、Clone、Drop 和回调仍可能恐慌。表中毒没有自动修复。
- [ARM64 Release 产物](evidence/RS-T7/release.log) 为 libnos_platform.rlib，311,930 字节，约 304.6 KiB。此值包含 Rust 元数据，不含下游泛型实例化和最终链接的依赖总量。工程没有 NOS 可执行文件。x86_64 以 CI 构建验证为据，未归档该架构的库尺寸。

## 评价

单库、静态分发和按操作添加的类型约束使简单表不必依赖订阅模型。Storage 的替换性已有独立测试，读写句柄承担明确的权限隔离。复杂度主要集中在槽位确认窗口、短周期折叠与文件故障边界，均有直接验证。没有发现为阶段验收需要拆库、引入中间层或删减接口的依据。轻量结论限于库的源码组织和依赖范围，不代表大表、深复制配置或大量订阅者的内存成本很低。
