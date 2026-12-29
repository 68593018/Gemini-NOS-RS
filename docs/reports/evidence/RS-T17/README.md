# RS-T17 证据索引

- [基线](base.log)、[清单与许可证](audit.log)、两架构四份 tree。audit.log 的包依赖列出声明项，包括未激活项。实际选配看 tree 和构建记录。
- [最终原型](final/) 对应 ca291afd75eb49d9c1f1c61454a59ce0ed3e589e。revision.log 核对长稳两进程的运行映像，release.sha 路径相对 prototypes/rs-t17。[工作区测试](workspace.log) 包含有序访问的编译反例。
- [最终原型 CI](ci-52491001649.json) 和[工件元数据](artifacts.json) 记录原生 runner 的步骤、时间、状态、工件名称及摘要。仓库没有复制 GitHub 托管的工件压缩包。
- [生产回归](regression/) 包含本机功能日志、故障复现、快速性能回归与历史校验。binaries.sha 路径相对仓库根。
- [早期试验](pilot/) 中 build-pilot.log 是测试对转义字符串处理错误的失败记录。build.log 已更正。parallel-first.log 和 parallel.log 为修改线程会合前的测量，parallel-retest.log 为修改后测量。parallel-loaded*.log 两次低于并行门槛。soak.jsonl 为在有序请求改动前启动的完整 600 秒复跑。此前会话中断的 371 秒片段未用于判定。最终版单独完整运行。
- [校验清单](SHA256SUMS) 路径相对本目录。测试命令、报告归档提交查询见[验收矩阵](../../RS-T17-verification.md)。
