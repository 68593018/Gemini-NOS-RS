# RS-T22 工程与历史回归

在 main 8202a49 上先跑默认工作区并保存 before.log。首次并行编译多组程序时，本机 verify 在 Debug 测试编译阶段超过原 180 秒限制，见 timeout.log。对四种组合执行 cargo test --no-run 预热编译缓存后完整重跑原脚本。未改超时、跳过用例或放宽断言。

| 工作区组合 | 通过 | 保留历史 |
|---|---:|---:|
| Debug 默认 | 134 | 130 |
| Debug 全功能 | 134 | 130 |
| Release 默认 | 134 | 130 |
| Release 全功能 | 134 | 130 |

脚本按测试名称多重集逐个核对。数字为执行成功的测试，不含 ignored。新增四项为隔离故障测试。原有随机差分、共享版本与回绕、订阅竞态、非 Clone、目录能力及实例隔离沿用原用例。Patricia 单独执行 Release --include-ignored，共 8 项，两种宽度分别留下 100000 字节操作轨迹。cargo fmt --all、fmt 检查、Clippy 两套 Feature 且拒绝警告、文档与编译失败断言通过。16 组选择构建及依赖裁剪见 [trees](evidence/RS-T22/trees/)，21 个阶段见 [results](evidence/RS-T22/results)。

Linux namespace 运行三路由器两主机，M0 至 M2 覆盖 Linux、Interface、Route、Forwarding、Management 和 Router。实测双向 Ping、65536 字节 TCP、双向 1024 字节 UDP、静态路由替换和删除、链路恢复、保存重启、外部路由冲突与退出后保留。M2 在 current 和 2 上各执行一次。另有 current、1、2、4、auto 五种 Runtime 冒烟。Startup 使用从 5b8bb7f 重建的 RS-T18 以及归档的 RS-T16 镜像，检查配置、RIB、FIB 与内核。见 router.log、topology.log、runtime-*.log、startup.log 和 archive.log。

新增测试模块入口位于 shared.rs 文件末尾，受 cfg(test) 保护。生产路径、Cargo 清单、锁文件、工作区成员、业务 Model、装配和 Patricia 文件未改。稳定性程序在加入该入口前构建，audit 对 shared.rs 使用 main 哈希，并单独验证差异仅为测试入口。脚本和示例均不新增 unsafe。CI 补充两个原生架构的 RS-T15 冒烟和 RS-T22 10K Release 抽样，后者不参与本机性能汇总。
