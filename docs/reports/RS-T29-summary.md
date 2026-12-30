# RS-T29 Route 增量计算与发布

**正式审核 CONDITIONAL READY，已快进合入 main。** V45、V46、V49、V50 的提交后回执已补入[矩阵](RS-T29-verification.md)。 普通单目的变更已消除全表选路、全 RIB 复制和双向全表比较。万路由计时超过建议的 80% 降幅。大范围接口变化耗时增加，产品订阅溢出仍会重建。CFG-L1～CFG-L8 正式逐号原文未找到，V2 保持 NOT VERIFIED。

## 审核问题与实测

1. **计算范围。** 配置变化只重算去重后的目的。新增与修改各访问 1 个候选，删除唯一候选访问 0 个，三者均计算 1 个目的。存在多个候选时仍完整比较同一目的的所有候选。范围为 1K～1M 的单候选实测，不把 1 当作任意输入的固定上限。
2. **差异与发布。** 三类正常单条操作各比较和发布 1 行。未变化的结果不发布。重建测试加入 2049 个不可达候选，配置订阅溢出后全量恢复，RIB 发布 0 行。初次 Ready、接口失效和恢复等条件见设计。
3. **Route 内部。** 五轮中位数如下。口径为候选计算加差异比较，单位 µs，不含事务、定位、apply_batch 或内核。短时测量受探针影响。

|万路由操作|RS-T28|RS-T29|降低|
|---|---:|---:|---:|
|新增|4658.7|3.68|99.921%|
|删除|4879.9|4.20|99.914%|
|修改|4680.9|2.68|99.943%|

100K 和 1M 单条修改分别为 2.76 和 4.64 µs。1M 的计算加比较从约 676 ms 降至 4.64 µs。1M 正常修改 10、100、1000 条分别为 10.64、69.20、653.84 µs。百倍批量开销主要随影响范围增长。

4. **产品与 Forwarding。** 万路由新增从提交到观察 RIB 为 16.48 → 9.34 ms，到 Forwarding 确认为 62.50 → 54.08 ms，另行核对内核为 124.02 → 113.51 ms。诊断副本三类单条操作的 Forwarding 累计约 85～88 ms，占定位、计算、比较、发布和 Forwarding 五段累计工作量的 99.985%～99.986%。异步并发、重复协调和观察窗口使该比例不能视为端到端耗时占比。Forwarding 未优化。四会话万路由全表 RIB 中位数 20.57 → 20.28 ms，FIB 30.32 → 29.87 ms，未观察到持续同向退化。混合写入的 RIB 观察中位数 8.60 → 13.97 ms，受并发请求及状态轮询影响，保留为待复核项。
5. **内存。** 保留原候选集和 published，增加网关依赖、接口行、直连拓扑与本批工作集。独立进程网关集合的 PSS 增量中位数在 10K 为 212 KiB，1M 为 13116 KiB，包含分配器影响。百万项真实 Manager 启动后 PSS 增加 1.13 MiB，单条修改后减少 265.17 MiB，全量恢复后增加 9.12 MiB。普通更新避免同时持有两套完整计算结果，分配器复用使进程差值与单独索引成本并不相等。
6. **一致性与并发。** 512 批事件逐批通过，14 个 M2 检查点一致。未发现选路、订阅、外部路由保护或 FIB 确认错误。新增反向依赖与配置集要同步维护。保留完整候选快照的读者不会引发后续小更新整表复制，但静态候选全量显示本身在视图读保护内复制。该查询的高并发成本尚未独立量化。
7. **启动。** 万路由未插桩主测首次 FIB 中位数 298.33 → 300.02 ms。独立诊断冷启每版 20 次，首次 FIB 最大分别 405.00 和 337.21 ms。未复现 887.739 ms 或 Interface 重复恢复。两版各 20 次均观察到 ENOBUFS 信号。初试曾在首次 Ready 后进入 Lost，正式复测 B 有 1 次需要重新核对。未关闭异常。
8. **历史风险。** 百万 RIB 精确点查散列与 Patricia 为 228 和 2132 ns，全表遍历为 4.66 和 34.01 ms。无界后代读取和 Resync 遇到写者时写入约 42.07 和 41.51 ms，64 行约 15.56 µs。四个订阅者并发恢复时写入 P99 约 515 µs。配置历史限制、Interface 重复恢复、Forwarding 全量对账、CLI 与读锁成本继续保留。

## 待裁决

同一网关承载全部静态路由时，反向范围会命中所有目的。构造受影响集合、逐目的查候选与更新决策的开销叠加。百万项内存实验 Down 从 636 ms 增至 1120 ms，Up 从 775 ms 增至 1607 ms，口径为接口写入至 Manager 就绪。1K 表修改全部 1000 条的内部开销也从 426 µs 增至 619 µs。建议评审后续是否允许针对已知大范围影响使用有序批量合并。当前未引入自动全表回退阈值。产品 1000 条事务超过 256 键，万路由批量恢复至内核核对从 103.46 增至 111.56 ms。订阅预算和全量恢复策略未变。

万路由产品独立接口复测中，Down 至目标 RIB 撤销为 11.84 → 20.21 ms，至内核核对为 21.02 → 27.69 ms。Up 至 RIB 恢复为 7.79 → 11.83 ms，至内核核对为 227.76 → 201.45 ms。恢复的端到端变化还受内核及调度影响，不抵消 Route 全范围退化。

## 回归与稳定性

工作区 fmt、clippy、测试、16 组选配、21 组历史回归及 RS-T28 的 5 项前缀测试通过。首轮两模式各 600 秒，合计 5941 轮配置和链路恢复、190112 次并发查询、100 次正常重启。因首轮启动脚本在子任务运行中编辑过，再以固定脚本独立复跑，两模式各 600 秒，合计 7449 轮、238368 次并发查询、100 次正常重启。两轮退出存活任务均为 0。

## 分支与审核

|项目|证据|
|---|---|
|快进前 main|aa357ea622226428526f5c94fc42387854f57d43|
|审定 RS-T28 和本次 main|aa117b2f0c52b0a2ae89e52ccdba64c823501813，[RS-T28 CI 52754250810](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52754250810)、[main CI 52764231091](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52764231091)|
|生产变更前基线|cb9d1a2|
|实现版本|30f7e7b5f55d5748017fdd88f615ccefdd755517，[实现 CI 52766627032](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52766627032)|
|最终提交|[rs-t29](https://github.com/68593018/Gemini-NOS-RS/tree/rs-t29)。7eee16ea89664bde3ec6beea6252bd94f951bf63，见[原生 CI](evidence/RS-T30/final.json)和[远端回执](evidence/RS-T30/remote)|

[基线](RS-T29-baseline-report.md) · [增量设计](RS-T29-incremental-design.md) · [差分](RS-T29-compatibility-report.md) · [性能](RS-T29-performance-report.md) · [稳定性](RS-T29-stability-report.md) · [未关闭事项](RS-T29-known-limitations.md) · [矩阵](RS-T29-verification.md)

生产变更限于 nos-route 的 lib.rs、select.rs 和 impact.rs，合计新增 301 行、删除 67 行。独立测试文件 218 行。Config Center、Data Core、Patricia、Forwarding、Product、CLI、Tokio 部署及依赖均未修改。原交付时尚未合入 main，后续合入记录见矩阵。

## 证据复算

使用完整 Git 历史，在原交付 SHA 的干净检出根目录运行。请从补充记录复制合入前的 remote 和 final.json，当前 main 已前进。解包基线后再解包验收归档。打开交付包时另有 final.json 和 remote，复制到解包目录后可复算最终矩阵。使用 Git 检出版本时可按下列命令重新获取回执，RUN_ID 为交付回执的最终运行编号。

```bash
e=docs/reports/evidence/RS-T29
out=$(mktemp -d)
(cd "$e" && sha256sum -c SHA256SUMS)
tar xzf "$e/baseline.tar.gz" -C "$out"
tar xzf "$e/acceptance.tar.gz" -C "$out"
python3 -B tools/t29/baseline.py "$out" | cmp - docs/reports/RS-T29-baseline-report.md
python3 tools/t28/diff.py "$out" | cmp - "$out/diff.log"
OUT="$out" bash tools/t29/run.sh report
cmp "$out/stats.csv" "$e/stats.csv"
cmp "$out/performance.md" docs/reports/RS-T29-performance-report.md
cmp "$out/stability.md" docs/reports/RS-T29-stability-report.md
python3 tools/t23/ci.py "$RUN_ID" rs-t29 "$(git rev-parse HEAD)" >"$out/final.json"
git ls-remote origin refs/heads/main refs/heads/rs-t29 >"$out/remote"
OUT="$out" bash tools/t29/run.sh verify
```

verify 返回 1 表示存在 FAIL，2 表示仍有 NOT VERIFIED。远端分支未来推进后需使用交付时的 remote 记录。归档矩阵不会将尚未生成的 CI 回执标为通过。原始输出保留实验分组和全部轮次，脚本拒绝缺少关键测量或变化数量不符的输入。

## 重新运行

要求 Linux namespace、iproute2、免交互 sudo、稳定版 Rust、Python 3 及足够内存。使用独立输出目录。先构建 nos-management 的 client 功能 nos-cli。对照版使用完整 Git 归档，不修改实际 checkout 中的生产代码。使用 bash tools/t29/run.sh，依次执行 build A aa117b2、build B 30f7e7b、baseline、diff、regression、soak、risk、perf。随后分别执行 bash tools/t29/links.sh 和 bash tools/t29/index_cost.sh，再执行 bash tools/t29/run.sh report。回归比较需要基线包中的 full-replay.log，也可先执行 bash tools/t29/reference.sh 生成。该脚本在临时副本中把同一差分测试挂入原版，原版生产算法保持不变。

risk 复用 T28 已有 A-storage、B-storage 和 locks，散列见 risk/binaries。重新构建可在 aa117b2 检出中分别调用 bash tools/t28/build.sh A aa357ea、bash tools/t28/build.sh B 3c27fc5 并各附一个已存在的日志目录，再执行 python3 tools/t28/locks.py。正式性能测试需等待本地编译和长稳完成。所有 Linux 路由操作都在临时网络命名空间执行。
