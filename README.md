# Gemini-NOS-RS

面向 Linux ARM64 和 x86_64 的 Rust 网络操作系统工程。第一阶段在 `nos-platform` 中提供强类型表、进程内共享读写句柄、有界状态订阅、单表批量访问与强类型配置中心，尚无可运行的 NOS。

安装 Git、Bash、rustup 和系统 C 链接器后，在仓库根目录执行：

```bash
./scripts/verify.sh
```

工具链由 `rust-toolchain.toml` 选择 stable。脚本检查格式、编译、Clippy、单元及文档测试、Release 构建和 API 文档。原始记录位于 `target/verification/`，生成的 API 文档入口为 `target/doc/nos_platform/index.html`。

- [第一阶段验收](docs/reports/RS-T7-summary.md) · [V1～V25 验证](docs/reports/RS-T7-verification.md) · [架构审核](docs/reports/RS-T7-architecture-review.md) · [代码与 API 清单](docs/reports/RS-T7-code-inventory.md)
- [RS-T6 最终性能](docs/reports/RS-T6.3-performance.md) · [稳定性与已知限制](docs/reports/RS-T6.3-stability.md)。性能专项已关闭，第一阶段等待架构审核。
- [总体架构](docs/architecture/software-architecture.md) · [架构决策](docs/architecture/architecture-decisions.md)
- [开发规范](docs/development/development-guide.md) · [研发路线](docs/development/roadmap.md)
- [RS-T0 交付报告](docs/reports/RS-T0-summary.md) · [持续验证](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml)
- [RS-T1 强类型表设计](docs/architecture/data/RS-T1-design.md)
- [RS-T2 公共数据共享与所有权](docs/architecture/data/RS-T2-design.md)
- [RS-T3 数据订阅与变化集合](docs/architecture/data/RS-T3-design.md)
- [RS-T4 单表批量访问](docs/architecture/data/RS-T4-design.md) · Linux 上独立运行 `./scripts/data-bench.sh`，结果见 `target/data-bench/`。
- [RS-T5 强类型配置中心](docs/architecture/config/RS-T5-design.md)
- RS-T6.1 性能工具只在 Linux Release 环境独立执行，不加入日常 CI。用 `./scripts/core-bench.sh --mode quick` 冒烟，`./scripts/core-bench.sh --mode standard --history` 执行 P1～P7 和 RS-T4 回放。可用 `--scenario P2-B --size 100000 --batch 64 --subscribers 4 --repeat 3` 选择负载。P8 单独运行 `./scripts/core-soak.sh 600 100000 256`。两者首行打印结果目录，使用 `python3 scripts/core-check.py <标准结果目录> --soak <P8目录>` 复核。
