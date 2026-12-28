# RS-T8 迁移与代表性负载对照

## 工程迁移

`b9be2b0` 已使用 crates/platform，无需移动或复制。原 Workspace 的一个库保留原名和目录，新增 crates/{contract,model,network,management} 四个库及 products/router 产品。根目录沿用 edition 2024、resolver 3、0.1.0 和 unsafe_code 禁令。锁文件只增加五个本地包与内部边，13 个第三方包的版本、来源、校验和及依赖表逐项一致。[原始差异](evidence/RS-T8/migration.log) · [自动核对](evidence/RS-T8/audit.log)

[代码计数](evidence/RS-T8/audit.py)按非空非独立注释行统计。延续 T7 的平台源码口径，含 83 行条件诊断。Model 夹具按测试统计。原始数据、报告附带脚本、清单、空行和生成物不计。

|区域|重构前|重构后|变化|
|---|---:|---:|---:|
|Platform 库|971|964|−7|
|Contract 库|0|9|+9|
|Model、Network、Management 默认代码|0|0|0|
|Router 入口|0|3|+3|
|上述非测试源码合计|971|976|+5|
|扣除诊断后的默认源码|888|893|+5|
|单元、集成和测试夹具|2101|2175|+74|
|文档示例|102|102|0|
|scripts|624|666|+42|
|tools Rust 驱动|1853|1853|0|

平台两个模块除原定义替换为重导出以外没有差异。原测试和工具源码未动。脚本改用 -p nos-platform 定位示例。订阅对照按被测版本取 Cargo.toml、Cargo.lock、crates 及存在的 products，旧版缺少示例时只在临时清单注册驱动。各次构建使用临时源码目录内的独立 target，避免 T6.3 曾遇到的旧产物复用。已有 Verify 工作流从仓库根调用 scripts/verify.sh，双架构路径仍正确，新增检查集中在该脚本。历史证据目录下用于复现旧版本的脚本原样保留，不作为当前 Workspace 入口。

## 配对条件

同一台双核 ARM64 Neoverse-N1，Ubuntu 26.04.1，Linux 7.0.0-1017-oracle，内存 12,503,683,072 字节，Rust/Cargo 1.101.0。两个独立工作树，`b9be2b0` → `0bd9856`。Release、锁定依赖、相同工具源码与参数，每组独立进程预热一次、正式三次取中位数。未绑核。x86_64 只做原生构建和回归，本次性能结论限于 ARM64。

```bash
# 两个工作树分别运行
./scripts/core-bench.sh --mode standard --scenario P1-single,P1-batch,P5-read,P2-B,P6-config --size 100000 --batch 64
# 在新工作树中，REV 依次取两版提交号
./scripts/subscription-bench.sh "$REV" --scenarios P2,P3,P6,P9 --sizes 100000 --batches 64,256
```

### T6.1 计数版

[前](evidence/RS-T8/core-before/raw.csv) · [后](evidence/RS-T8/core-after/raw.csv) · [31 行配对与各轮范围](evidence/RS-T8/core-pair.csv)。bench-metrics 开启，每版 9 组、124 条含预热的阶段记录。P2-B 覆盖 0、1、4、8、16 槽。P5-read 为四读者竞争，P6-config 为 10 万项配置、8 接收者。除配置外单位为百万项/s。

|场景|重构前|重构后|后 / 前|
|---|---:|---:|---:|
|单写插入|7.597|7.898|1.040|
|单写更新|8.767|8.476|0.967|
|单写查询|14.947|15.167|1.015|
|64 批更新|13.306|12.639|0.950|
|四读者并发写|5.131|2.481|0.484|
|四读者合计读取|5.139|4.965|0.966|
|四槽写 / 消费|1.420 / 4.285|1.371 / 4.859|0.965 / 1.134|
|十六槽写 / 消费|0.482 / 5.109|0.377 / 5.115|0.783 / 1.001|
|配置 begin 次/s|18734|16654|0.889|
|配置 commit 次/s|14135|14397|1.019|
|配置 rollback 次/s|7817|7778|0.995|

### T6.2 无插桩订阅基准

[前](evidence/RS-T8/sub-before/standard.csv) · [后](evidence/RS-T8/sub-after/standard.csv) · [全组配对](evidence/RS-T8/sub-pair.csv)。每版 8 组、32 条含预热的标准记录，另有 8 条独立 bench-profile 诊断。下表仅列标准写吞吐，单位百万次更新/s。P2、P3 写完后排空，P9 有三快一慢，P6 的 16 个键周期与 16 个槽是两个独立参数。

|场景|批长 64 前 → 后|批长 256 前 → 后|
|---|---:|---:|
|P2 单槽不同键|6.940 → 6.590|7.248 → 7.415|
|P3 四槽不同键|2.356 → 2.357|2.265 → 2.433|
|P6 热点周期折叠|8.524 → 8.479|19.352 → 19.383|
|P9 并发混速|2.299 → 2.202|2.945 → 2.763|

## 回落复核

1. **交替顺序**。两版原生二进制与[构建哈希](evidence/RS-T8/rebuild.log)分开保留记录。每个用例先各预热一次，再做 12 对，奇偶轮对调先后。见[逐轮数据](evidence/RS-T8/alternating.csv)、[中位数与范围](evidence/RS-T8/alternating.log)。16 槽写入后/前为 1.076，消费 1.006，批更新 1.004，配置 begin 1.035、commit 1.007、receive 0.949。原先 16 槽和 begin 的大幅下降没有稳定复现。P9 批长 256 写为 0.959。四读者并发写仍为 0.657，需单独看待。
2. **四读者专项复核**。每组按 ABBA、BAAB 交替，排除第一个预热块。10 万项每版 48 次，百万项每版 12 次。两种规模仅各自配对。[10 万逐轮](evidence/RS-T8/contention.csv) · [汇总](evidence/RS-T8/contention.log) · [百万逐轮](evidence/RS-T8/million/contention.csv) · [汇总](evidence/RS-T8/million/contention.log)。

|P5-read，批长 64|写 M项/s|读取 M项/s|写总时间 ms|写 P99.9 µs/批|
|---|---|---|---|---|
|10 万|4.470 → 3.863|5.105 → 5.085|22.37 → 25.89|2012 → 2015|
|百万|4.211 → 4.131|4.285 → 4.299|237.48 → 242.05|38.98 → 72.40|

3. **解释与裁决**。双核上一个写者和四个读者竞争。十万项只有 1,563 批，少数毫秒级停顿对短写窗口占比很高。按各版本写吞吐排序，最慢四分之一与最快四分之一的 P99.9 中位数分别为旧版 4.010 / 0.053 ms、新版 3.942 / 0.049 ms。独立 P5-lock 诊断中，十万项写阶段耗时中位数 23.11 → 25.75 ms，累计等写锁 0.210 → 0.236 ms、持锁 11.210 → 11.235 ms。各列独立取中位数，计时有开销，无法把差值全部归因于锁等待。P5-read 不注册订阅者，迁移也没有引入平台运行路径上的额外调用。数据与短窗口调度波动相符，但没有证明差异完全由调度造成。百万项写吞吐差缩至约 −1.9%，尾延迟仍有变化。保留十万项约 −13.6% 的未完全解释风险，不能宣称性能等价。

复跑补测使用两个独立检出的 target 目录，各自将 core-bench 的 bench-metrics 和 bench-profile Release 可执行文件分别复制为 metrics、profile，将无特性 subscription-bench 复制为 standard。向 [interleave.py](evidence/RS-T8/interleave.py)、[contention.py](evidence/RS-T8/contention.py) 和[百万项脚本](evidence/RS-T8/million/contention.py)依次传入旧、新 target 路径。补测结果单列，未覆盖首轮数据，未开展优化。
