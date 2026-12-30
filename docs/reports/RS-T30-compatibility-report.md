# RS-T30 兼容性审计

与 7eee16ea89664bde3ec6beea6252bd94f951bf63 对照，生产代码、依赖、公共表、产品装配和 Runtime 均未修改。Release 探针只在临时副本中编译。正式产品测试沿用 256 键配置容量，1000 键超限不能作为正常增量样本。1M 仅用于内存实验。

原实现的三路由器两主机拓扑、四会话查询、静态增删改、链路切换和 Startup 见基线包。此处没有 RS-T30 新实现的行为兼容、订阅者重建、逐批差分或双架构结论。RS-T29 及合入 main 的 CI 只覆盖相应修订。
本地修改前 cargo fmt --all -- --check、cargo clippy --locked --workspace --all-targets -- -D warnings、cargo test --locked --workspace 退出码均为 0。原始输出在 baseline.tar.gz 的 workspace.log。
