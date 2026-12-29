# RS-T17 回归与生产完整性

固定基线为 [main b1b9607533990d139d96be11f864a15f2836ad94](https://github.com/68593018/Gemini-NOS-RS/commit/b1b9607533990d139d96be11f864a15f2836ad94)。本轮从远端已有 rs-t17 的 483bc3d79d453bf8747ea25f5cb4f1b48f6e7dd7 延续，未合入 main。

[原型工作流](../../.github/workflows/rs-t17.yml)对每次分支推送在 ubuntu-24.04-arm 和 ubuntu-24.04 分别执行以下检查。

1. HEAD 与触发 SHA 相同，基线为祖先。对照源码清单与归档摘要，检查生产目录、根 Cargo.toml、Cargo.lock、脚本、工具和 Rust 工具链文件没有变动。
2. Rust stable 预取锁定依赖，fmt、Clippy、工作区测试和编译反例。Release 运行 Edge、Full 的双模式启停、信号与异常，独立子进程检查停止超时。临时工作区验证离线裁剪、生成代码与 ThinLTO。
3. [生产回归脚本](../../prototypes/rs-t17/tests/regression.sh)执行生产 verify.sh、Linux、Interface、Route、Forwarding、Management、Router、M2 拓扑、current/1/2/4/auto 及生产 Verify 的 quick 冒烟项。回归完成后再比对生产源码和清单。未在 CI 重跑原型完整性能矩阵和 600 秒持续试验。
4. 上传各架构 environment、clippy、test、process、stop、build 和 regression 记录。GitHub 工件有保留期限。

[本机 ARM64 回归日志](../../prototypes/rs-t17/evidence/regression.log)为源码入库前的工作区结果，末行 PASS M0-M2 local。V37 的远端判据取自本轮实际提交的两个 job 及步骤，详见[验收索引](RS-T17-verification.md)。历史 RS-T16 和旧版原型 CI 仅供基线追溯。

在仓库根目录可复查生产文件及交付范围。

```bash
base=b1b9607533990d139d96be11f864a15f2836ad94
git diff --exit-code "$base" HEAD -- crates products Cargo.toml Cargo.lock scripts tools rust-toolchain.toml
git diff --name-only "$base" HEAD -- . ':!docs' ':!prototypes'
```

第一条 diff 应为空，第二条仅列出 .github/workflows/rs-t17.yml。
