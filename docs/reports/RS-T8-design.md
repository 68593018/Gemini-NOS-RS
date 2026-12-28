# RS-T8 工程与契约设计

## 目标

把公共数据类型所需的最小契约从通用运行机制中分出。原先只有 nos-platform，未来若 Model 直接使用其 Trait 就会连带依赖运行机制。两个 Trait 不引用任何平台内部类型，迁移不需要新增基础类型、注册表或适配器。

## 允许方向与当前实际引用

|成员与路径|类型和职责|允许直接依赖的内部成员|当前声明|
|---|---|---|---|
|[nos-contract](../../crates/contract/src/lib.rs)|库，类型规格和校验契约|无|无内部或外部依赖|
|[nos-platform](../../crates/platform/src/lib.rs)|库，通用数据机制，后续承载 Linux 适配|Contract|Contract|
|[nos-model](../../crates/model/src/lib.rs)|库，公共配置、状态与校验的归属|Contract|可选 Contract，仅 test-model 特性使用|
|[nos-network](../../crates/network/src/lib.rs)|库，未来的接口、路由、转发与业务私有状态|Model、Platform|无|
|[nos-management](../../crates/management/src/lib.rs)|库，未来的 CLI、配置和业务查询|Network、Model、Platform|无|
|[nos-router](../../products/router/src/main.rs)|二进制，产品入口|Management、Network、Model、Platform|只在 dev-dependencies 引用 Model 与 Platform|

当前默认生产图只有 Platform → Contract。Router 使用 Cargo 编译期包名和版本，未拉入运行时。可选测试类型在启用 test-model（含 all-features）时可见，没有定义生产网络模型。跨库测试放在产品侧，避免在 Model 与 Platform 间添加反向测试依赖。

[检查程序](../../scripts/check-workspace.py)通过 Cargo Metadata 核对成员、目标类型、包名与本地路径，并检查普通、可选、测试及构建依赖声明。允许图本身无环。Contract 不能声明外部依赖。测试时在临时副本给 Model 注入对 Platform 的开发依赖，检查程序如期拒绝，见[正反例](evidence/RS-T8/dependencies.log)。

## 兼容性

|定义位置|保留的访问路径|保持不变的内容|
|---|---|---|
|nos_contract::TableSpec|nos_platform::data::TableSpec|关联类型 Key、Entry 和 NAME 常量|
|nos_contract::Validate|nos_platform::config::Validate|关联类型 Error 及 validate(&self) 返回 Result<(), Self::Error>|

两个定义连同注释逐字迁移，旧路径直接重导出。没有给所有模型添加 Clone、Hash 或线程约束。Storage、Table、读写句柄、状态订阅、配置事务、持久化和错误类型仍属于 Platform。旧路径兼容检查使用任意泛型实现者验证双向约束，[产品测试](../../products/router/tests/model.rs)让 Model 实现的新路径契约实际进入 Table 和 Config，校验失败仍携带模型提供的原始错误。

## 已确认但尚未执行的 M2 设计

Product 负责 Tokio Runtime、显式依赖注入及启停。普通 Rust 对象与 Tokio Task 承载业务。公共类型进入 Model，业务私有状态留在 Network。管理面通过业务 Query API 获取结果，调用可以直接完成，无统一查询协议，也无必须经过任务的要求。当前没有业务、CLI、Netlink、统一 Actor、动态 Schema、服务发现或 HAL。后续事项仅列在[路线](../development/roadmap.md)。
