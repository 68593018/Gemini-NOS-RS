# RS-T28 交付摘要

## 版本与审核入口

|对象|记录|
|---|---|
|快进前 main|4bd5b0797968bd09ee82f116057e8ffe3bcb17b5|
|审定 RS-T27 与本任务 main 基线|aa357ea622226428526f5c94fc42387854f57d43，[分支 CI 52725780088](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52725780088)、[main CI 52742108752](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52742108752)|
|配置专项|[CLOSED WITH KNOWN LIMITATIONS](RS-T27-closure.md)，全部遗留项保持开放|
|迁移前审计与基线归档|2caaba0，在生产代码变更之前提交|
|迁移实现与双架构 CI|3c27fc5d50bb9336f0a8a187a17abccd1a9f2343，[运行 52744333171](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52744333171)|
|交付分支|[rs-t28](https://github.com/68593018/Gemini-NOS-RS/tree/rs-t28)，归档提交的完整 SHA 与原生 CI 回执见交付消息|

[迁移前后架构、创建位置与代码规模](RS-T28-rib-fib-migration.md) · [PrefixKey 和查询接口](RS-T28-prefix-query-report.md) · [业务差分](RS-T28-compatibility-report.md) · [性能](RS-T28-performance-report.md) · [稳定性](RS-T28-stability-report.md) · [验收矩阵](RS-T28-verification.md) · [限制](RS-T28-known-limitations.md)

两个业务分别创建独立的 PatriciaTrie，均保留唯一写者。Product 显式传递读写句柄，两个 Query 的全表读取利用有序范围省去后排序。Data Core 共享内核、静态路由选择、Linux 所有权规则及 Config Center 均未修改。四个生产文件增加 144 行、删除 32 行。14 个真实网络检查点、实际发布序列和两类模型的 128 批差分均一致。双模式各运行 600 秒，完成 100 次正常重启及 4829 轮组网变更，退出存活任务为零。

## 证据复算

从仓库根目录运行。baseline.tar.gz 是迁移前归档。acceptance.tar.gz 包含最终对照与完整回归，后解包以使用同步后的 A.diff。开发期间未同步的原始对照和轮询诊断保留在 dev。汇总 CSV 的单位按性能报告，原始时延默认 ns，字段后缀 _us 表示 µs。

```bash
e=docs/reports/evidence/RS-T28
out=$(mktemp -d)
(cd "$e" && sha256sum -c SHA256SUMS)
tar xzf "$e/baseline.tar.gz" -C "$out"
tar xzf "$e/acceptance.tar.gz" -C "$out"
python3 tools/t28/report.py "$out" > "$out/rebuilt.md"
python3 tools/t28/stability.py "$out" > "$out/rebuilt-stability.md"
cmp "$e/summary.csv" "$out/summary.csv"
cmp "$e/regressions.csv" "$out/regressions.csv"
scripts/t28.sh verify "$out" > "$out/matrix.md"
diff -u docs/reports/RS-T28-verification.md "$out/matrix.md"
```

只要仍有 NOT VERIFIED，verify 会打印完整矩阵并返回非零状态。复核最终提交可执行下列命令，将 RUN_ID 设置为交付消息列出的运行编号，检出对应提交后执行。再执行 scripts/t28.sh verify "$out" 生成含 V49 的最终矩阵。归档提交的 CI 在推送后才生成，归档中的 code.json 固定记录受测实现，交付回执另行验证。

```bash
python3 tools/t23/ci.py "$RUN_ID" rs-t28 "$(git rev-parse HEAD)" > "$out/final.json"
```

完整重跑需完整 Git 历史、Linux 网络命名空间、免交互 sudo、Rust 稳定工具链、Python 3 和 iproute2。脚本从 Git 归档构建，先确认工作区源码与受测提交一致。依次执行 scripts/t28.sh 的 baseline、build、locks、check、changes、regression、soak、perf、repeat、report。ci 子命令另接输出目录、CI 编号和对应 SHA。快进记录、最初 refs 及审定回执从原始基线归档保留，复测无需移动 main。测试在临时命名空间中运行，不向主机路由表写入实验路由。

RS-T28 等待正式审核。未将本阶段合入 main，未启动 RS-T29。

## 退化分析与后续边界

[退化清单](evidence/RS-T28/regressions.csv)列出四轮中位数比值超过 1.10 的所有可比项。最后一列给出同轮超过阈值的次数，四次均超过的项目优先定位。RSS 和 PSS 是进程读数，不能简单等同节点分配量。计时探针、调度和系统调用可能影响 CLI 尾部和业务收敛。

* PatriciaTrie::get 经 longest_match 遍历覆盖路径后再核对长度。散列点查变为逐节点跟随指针。精确基准以步长 7919 跨工作集，LPM 另有自己的输入序列，不能直接用后者代替前者。公共句柄还含读锁和动态调用。
* 插入要检查规范化并处理公共前缀分裂，删除会合并空分支。批量变更复用相同操作，另有版本、变化集登记成本。连续 /32 在树中同时产生叶节点和纯分支，每个独立分配的节点都含可选行。散列扩容余量随规模变化，不能用固定倍数推算容量。
* 遍历和 Resync 经 walk 访问树的分支和叶子，内存局部性不同于扫描散列表。全表显示省去排序，但仍要在读锁内复制，随后格式化和传输。无限后代与全量恢复会延长写者等待。有界页仅限制单次工作量，长读锁归 RS-T36，CLI 分页归 RS-T34。
* 历史百万配置 Begin 28.7 ns、单键 Commit 9.32 µs、Startup 4.68 s 沿用 RS-T27。此次只抽测万行配置，见 config/model-10000.csv。保留 CFG-L1～CFG-L8、Route 全量计算和 Forwarding 全量对账问题。不得按本轮数值关闭这些事项。

## 验收建议

**CONDITIONAL READY，待架构审核。** 正式矩阵对未核实项保留 NOT VERIFIED。V2 的专项状态和八个编号已保留，原审核编号逐项对应仍待核。V49 以归档提交推送后另取的回执为准。

* 百万项内存 RIB 精确查询从 195.5 ns 增至 1565.5 ns，全表遍历从 3.61 ms 增至 26.40 ms，进程 RSS 从 148.1 MiB 增至 185.2 MiB。表尾 64 行约 1.07 µs。全后代读取同时遇到写者时写入约 31.72 ms，改取 64 行时约 18 µs。百万档没有进行 Linux 下发。
* 万路由单会话 RIB 精确 Query 从 0.22 增至 0.36 µs，端到端中位数从 38.48 到 40.38 µs。精确查询 P99 在多个组合持续变慢，点查路径成本与调度尾延迟需分开看，小样本无法隔离每次尖峰。
* 万路由 Down 至首次观测 RIB 变更从 0.72 到 2.23 ms，批量撤销需删除并压缩分支，观测也受接口发布与轮询影响。内核核对完成为 21.19 和 22.28 ms。诊断删除的内核操作从 56.3 到 86.8 µs，同一 Netlink 实现，缺乏将差异归因于索引的证据。保留两项复测。
* 万路由启动至 FIB 为 309.6 和 309.9 ms，新增至内核核对为 135.5 和 135.4 ms。诊断新增的 Forwarding 累计约 96.2 和 87.7 ms，含多轮处理。启动出现 ENOBUFS 后自动重同步，耗时波动明显。两版均低于历史 470 和 181 ms，无法据此认定迁移改善收敛或两版性能等价。

换序启动中位数 A 248.5 ms、B 311.2 ms，新增 A 137.4 ms、B 135.9 ms。换序 B 第 1 轮首次 RIB 10002，Interface 恢复两次，FIB 就绪时已观察到 RIB 50010，写入 37058 次。887.739 ms 全额纳入统计。该轮最终摘要与常规样本不同。另取 A 的完整参考状态 reference.log，先验证其摘要与主测一致，再仅对其中 version 和 rib_seen 加上启动实测差值 40008，复算摘要与异常轮完全相同。最终行、失败和内核表一致，未证明恢复过程中的发布历史一致。此现象保留为启动尾延迟风险。
