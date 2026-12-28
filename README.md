# Gemini-NOS-RS

面向 Linux ARM64 和 x86_64 的 Rust 工程。M0/M1 数据核心已验收并保留已知限制。当前 M2 的 RS-T8 交付五个库与一个产品入口，尚无网络业务或长期运行的 NOS 服务。

安装 Git、Bash、Python 3、rustup 和系统 C 链接器后，在仓库根目录执行

```bash
./scripts/verify.sh
cargo run --release --locked -p nos-router
```

Router 输出 `nos-router 0.1.0` 后退出。工具链由 rust-toolchain.toml 选择 stable。验证脚本核查依赖方向、格式、普通与全特性目标、Clippy、Debug 与 Release 测试、文档测试、构建及产品运行。日志见 target/verification/，API 文档见 target/doc/nos_platform/index.html 和 target/doc/nos_contract/index.html。

- [RS-T8 验收](docs/reports/RS-T8-summary.md) · [设计](docs/reports/RS-T8-design.md) · [迁移与性能](docs/reports/RS-T8-migration-report.md) · [验证矩阵](docs/reports/RS-T8-verification.md)
- 新模型按需使用 `nos_contract::{TableSpec, Validate}`。原 `nos_platform::data::TableSpec` 和 `nos_platform::config::Validate` 导入继续有效。
- Model、Network 和 Management 当前只提供工程边界，Model 另有测试专用样例。运行时、Linux 接口和 CLI 尚未接入。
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
