# RS-T36 版本清单

生产与 T35 归档 4144e1c8c80417d9f020f23d11f9a0985faf8c2b 相同。包版本 0.1.0，edition 2024，resolver 3。来自 cargo metadata --locked --no-deps，普通直接依赖，? 表示可选。测试与示例依赖见各清单，完整传递锁见 [Cargo.lock](../../Cargo.lock)。特性展开见[选配说明](RS-T34-feature-selection.md)。

|包|职责|直接依赖|Feature|
|---|---|---|---|
|[nos-contract](../../crates/contract/Cargo.toml)|表、校验与前缀契约|—|—|
|[nos-cli-spec](../../crates/syscomp/cli/Cargo.toml)|声明、匹配和参数校验|—|—|
|[nos-platform](../../crates/platform/Cargo.toml)|表、配置、Linux|nos-contract, serde 1.0.230, serde_json 1.0.157, tokio 1.55.1, rtnetlink 0.24.0?|bench-metrics, bench-profile, linux-access|
|[nos-management](../../crates/syscomp/management/Cargo.toml)|事务、会话和客户端|nix 0.31.4?, nos-cli-spec?, nos-contract?, nos-forwarding?, nos-interface?, nos-model-interface?, nos-model-route?, nos-platform?, nos-route?, serde 1.0.230?, serde_json 1.0.157?, tokio 1.55.1?|client, forwarding, interface, route, server|
|[nos-forwarding](../../crates/router/forwarding/Cargo.toml)|FIB 调和及 Query|nos-cli-spec?, nos-model-forwarding, nos-model-route, nos-platform, nos-route, tokio 1.55.1|cli|
|[nos-model-forwarding](../../crates/model/router/forwarding/Cargo.toml)|确认路径模型|nos-contract, nos-model-route|—|
|[nos-model-route](../../crates/model/router/route/Cargo.toml)|IPv4 选路模型|nos-contract, serde 1.0.230|—|
|[nos-route](../../crates/router/route/Cargo.toml)|选路及 RIB Query|nos-cli-spec?, nos-model-interface, nos-model-route, nos-platform, tokio 1.55.1|cli, test-support|
|[nos-model-interface](../../crates/model/network/interface/Cargo.toml)|接口配置与状态模型|nos-contract, serde 1.0.230|—|
|[nos-interface](../../crates/network/interface/Cargo.toml)|接口观察及 Query|nos-cli-spec?, nos-model-interface, nos-platform, tokio 1.55.1|cli|
|[nos-router](../../products/router/Cargo.toml)|进程装配和监督|nos-forwarding, nos-interface, nos-management, nos-platform, nos-route, tokio 1.55.1|—|

Management 的 client 独立，server 加 interface、route、forwarding 任意子集共八种，域特性开启 server 和相应依赖。业务 cli 按需引入命令库，forwarding/cli 带 route/cli。Router 无业务开关。Linux 使用 linux-access，诊断特性不计入普通性能样本。禁止下层引用上层、Model 引用业务或 Platform 引用 Model，禁止通过全局目录绕过显式接线。Cargo 构建与 scripts/check-workspace.py、tools/t34/edges.py 共同核查。

本机 Ubuntu Linux aarch64、rustc 1.101.0 (4fe83d837)、Cargo 1.101.0 (6b5fa4792)。rust-toolchain.toml 为 stable minimal 加 rustfmt/clippy，非永久锁定编译器。GitHub 使用 Ubuntu 24.04 和 24.04-arm 原生 stable。构建命令见[产品指南](../user-guide/router.md)，主程序默认 Release --locked，客户端另启 client。原始散列见[输入清单](evidence/RS-T36/inputs.sha256)和[外层校验](evidence/RS-T36/SHA256SUMS)。

[合入前](evidence/RS-T36/rs-t35.json) 52945617242，[合入后](evidence/RS-T36/main.json) 52949612926。最终归档不能在自身内容中写入自指 SHA。以 git rev-parse HEAD、远端 rs-t36 与 [Verify](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml?query=branch%3Ars-t36) 同一 head_sha 的 push 回执为准。每架构 artifact 内 revision.log 绑定提交、机器架构、Run URL、锁文件和二进制散列。提交后回执随交付消息提供。

在干净的 rs-t36 检出中运行 `python3 -B tools/t36/receipt.py RUN_ID target/t36/final`，用 Verify 实际编号替换 RUN_ID。工具核对父提交、远端、输入文件、证据包和两个原生作业，生成含最终 SHA、作业编号的 JSON 回执和终版 V1–V32，不修改 Git 归档。
