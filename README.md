# Gemini-NOS-RS

面向 Linux ARM64 和 x86_64 的 Rust 工程。M0/M1 数据核心已验收并保留已知限制。M2 的 RS-T14 将 Interface、IPv4 Route、Forwarding 和本地 Management 集成到正式 nos-router。见 [Router 使用指南](docs/user-guide/router.md) 和 [验收报告](docs/reports/RS-T14-summary.md)。

M3 Scalable NOS 的正式 Workspace 含 10 个成员。[目录和职责](docs/reports/RS-T18-crate-structure.md) · [依赖与裁剪](docs/reports/RS-T18-dependency-report.md) · [验证状态](docs/reports/RS-T18-verification.md)。独立原型保存在 `prototypes/rs-t17`，不参与正式构建。

安装 Git、Bash、Python 3、rustup 和系统 C 链接器后，在仓库根目录执行

```bash
./scripts/verify.sh
cargo run --release --locked -p nos-router -- --version
```

使用 `--version` 查看版本。正常运行前需准备私有目录和独立网络环境。工具链由 rust-toolchain.toml 选择 stable。验证脚本核查依赖方向、格式、普通与全特性目标、Clippy、Debug 与 Release 测试、文档测试、构建及产品运行。日志见 target/verification/，API 文档见 target/doc/nos_platform/index.html 和 target/doc/nos_contract/index.html。

- [RS-T8 验收](docs/reports/RS-T8-summary.md) · [设计](docs/reports/RS-T8-design.md) · [迁移与性能](docs/reports/RS-T8-migration-report.md) · [验证矩阵](docs/reports/RS-T8-verification.md)
- 新模型按需使用 `nos_contract::{TableSpec, Validate}`。原 `nos_platform::data::TableSpec` 和 `nos_platform::config::Validate` 导入继续有效。
- 三个 Model 分别提供接口、路由和转发模型，对应业务 Crate 负责协调与查询，Management 提供本地会话、配置和业务展示。Router 创建运行时，注入统一配置、公共表及业务查询对象。
- [第一阶段验收](docs/reports/RS-T7-summary.md) · [V1～V25 验证](docs/reports/RS-T7-verification.md) · [架构审核](docs/reports/RS-T7-architecture-review.md) · [代码与 API 清单](docs/reports/RS-T7-code-inventory.md)
- [RS-T6 最终性能](docs/reports/RS-T6.3-performance.md) · [稳定性与已知限制](docs/reports/RS-T6.3-stability.md)。第一阶段以已知限制关闭。
- [总体架构](docs/architecture/software-architecture.md) · [架构决策](docs/architecture/architecture-decisions.md)
- [开发规范](docs/development/development-guide.md) · [研发路线](docs/development/roadmap.md)
- [RS-T0 交付报告](docs/reports/RS-T0-summary.md) · [持续验证](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml)
- [RS-T1 强类型表设计](docs/architecture/data/RS-T1-design.md)
- [RS-T2 公共数据共享与所有权](docs/architecture/data/RS-T2-design.md)
- [RS-T3 数据订阅与变化集合](docs/architecture/data/RS-T3-design.md)
- [RS-T4 单表批量访问](docs/architecture/data/RS-T4-design.md) · Linux 上独立运行 `./scripts/data-bench.sh`，结果见 `target/data-bench/`。
- [RS-T5 强类型配置中心](docs/architecture/config/RS-T5-design.md)
- RS-T6.1 性能工具只在 Linux Release 环境独立执行，不加入日常 CI。用 `./scripts/core-bench.sh --mode quick` 冒烟，`./scripts/core-bench.sh --mode standard --history` 执行 P1～P7 和 RS-T4 回放。可用 `--scenario P2-B --size 100000 --batch 64 --subscribers 4 --repeat 3` 选择负载。P8 单独运行 `./scripts/core-soak.sh 600 100000 256`。两者首行打印结果目录，使用 `python3 scripts/core-check.py <标准结果目录> --soak <P8目录>` 复核。

## RS-T9 Linux Access

在 Linux 运行 `cargo test -p nos-platform --features linux-access --locked`。默认 Data Core 不启用 Netlink。调用者进入目标网络命名空间并启用 Tokio I/O 和时间驱动，先调用 `Events::subscribe()`，再用 `Linux::connect()` 查询内核。初始化不修改转发开关。

`./scripts/linux-test.sh functional` 使用 sudo、iproute2、setpriv 和 timeout 创建临时双 Namespace，修改其中的 Veth、IPv4 地址、路由及转发。省略参数加跑 300 秒负载。权限或内核能力不足会失败。

[交付](docs/reports/RS-T9-summary.md) · [API 和边界](docs/reports/RS-T9-design.md) · [依赖](docs/reports/RS-T9-dependency-report.md) · [验证](docs/reports/RS-T9-verification.md) · [稳定性](docs/reports/RS-T9-stability-report.md)

## RS-T10 Interface

Linux 上用 `cargo build -p nos-interface --locked` 选配 Interface。Platform 默认图不拉入 Netlink。集成程序组装一个 Tokio 业务 Task，从 Config Center 读取配置，通过 Platform 下发并回读内核，批量更新 InterfaceTable。Query 提供结构化只读查询。配置提交与应用结果独立，查询时检查版本和同步有效性。

`./scripts/interface-test.sh functional` 需要 sudo -n、iproute2、ping 和 timeout。测试在临时 Namespace 中执行，只有对端由脚本预配地址。无参数另运行 300 秒稳定性测试。

[交付](docs/reports/RS-T10-summary.md) · [设计](docs/reports/RS-T10-design.md) · [验收](docs/reports/RS-T10-verification.md) · [稳定性](docs/reports/RS-T10-stability-report.md)

## RS-T11 IPv4 Route

Linux 上执行 `cargo build -p nos-route --locked` 可独立构建 Route，未引入 Netlink。集成程序通过同一配置事务驱动 Interface 和 Route。Route 从有效接口状态生成直连路由，解析静态下一跳，按目的前缀发布唯一优选结果。Query 的 Ready 与 Selected 只说明 NOS RIB 状态。Linux 路由下发由 Forwarding 负责。

- `./scripts/route-test.sh functional` 运行真实 Namespace 联动，需要 sudo -n、iproute2 和 ping。省略参数另跑 300 秒混合负载。
- `cargo run -p nos-route --release --locked --example route-scale` 用内存接口状态测量 100、1,000、10,000 条静态路由。
- [交付](docs/reports/RS-T11-summary.md) · [设计](docs/reports/RS-T11-design.md) · [验收](docs/reports/RS-T11-verification.md) · [稳定性与延迟](docs/reports/RS-T11-stability-report.md)

## RS-T12 IPv4 Forwarding

Linux 上用 `cargo build --locked -p nos-forwarding` 构建。Forwarding 从有效 RIB 协调 main 表，确认内核路径后发布 FibTable。查询时同时查看同步状态和每条应用结果。调用方管理命名空间、运行时、IP 转发开关和停止顺序。

在具备免交互 sudo、iproute2、ping 和 Python 3 的 Linux 测试机执行以下命令。脚本创建并回收隔离的网络命名空间。

```bash
./scripts/forwarding-test.sh functional
./scripts/forwarding-test.sh scale
./scripts/forwarding-test.sh stress
```

[交付](docs/reports/RS-T12-summary.md) · [设计](docs/reports/RS-T12-design.md) · [验收矩阵](docs/reports/RS-T12-verification.md) · [规模与稳定性](docs/reports/RS-T12-stability-report.md)

## RS-T13 本地管理

单独构建客户端不引入 Network 或 Netlink。服务端由调用方注入 Config Center 和业务 Query。测试组装从空配置启动，R1、R2、R3 由独立 nos-cli 配置。需与 RS-T12 相同的 Linux 环境及免交互 sudo。

```bash
cargo build --locked --release -p nos-management --features client --bin nos-cli
./scripts/management-test.sh functional
./scripts/management-test.sh scale
./scripts/management-test.sh stress
```

[CLI 命令参考](docs/user-guide/cli-reference.md) · [交付](docs/reports/RS-T13-summary.md) · [设计](docs/reports/RS-T13-design.md) · [验收](docs/reports/RS-T13-verification.md) · [稳定性及性能](docs/reports/RS-T13-stability-report.md)

## RS-T14 正式产品

`./scripts/verify-router.sh functional` 构建两个 Release 程序，在临时五个 Namespace 内用独立 CLI 配置三个正式 Router，并验证 Save、无回放重启、双向 Ping、TCP 内容及异常退出。需要 Linux、iproute2、iputils、util-linux、Python 3 和免交互 sudo。可另选 `scale` 或 `stress`，日志写入 target/verification。

[产品组装](docs/reports/RS-T14-design.md) · [V1～V50](docs/reports/RS-T14-verification.md) · [资源与恢复](docs/reports/RS-T14-stability-report.md)
