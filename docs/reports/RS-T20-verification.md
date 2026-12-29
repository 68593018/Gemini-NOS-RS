# RS-T20 · 自动化验收

[实仓](https://github.com/68593018/Gemini-NOS-RS)原 main 为 5b8bb7f74e5229e4d8202c670c6c89ee869c13f3。核对本地工作区、远端引用、Git 对象、RS-T19 的 73 项证据校验及 [52629920602](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52629920602) 后，以 git merge --ff-only 快进至 f49286d752faff85ad061a7ecd43b63389b1b2ec。确认 [main 52634362784](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52634362784) 双架构成功，再次核对远端后从该提交创建 rs-t20。

[证据目录](evidence/RS-T20)保存原始日志、二进制哈希、CI 作业回执与计时数据。storage.rs 指 [Platform 实现](../../crates/platform/src/data/storage.rs)。各项基础断言见 [btree.rs](../../crates/platform/tests/btree.rs)，回绕测试见 [shared.rs](../../crates/platform/src/data/shared.rs) 的 public_wrap。脚本在数据不完整、回归项缺失或作业提交不匹配时退出失败。

## 复现

在具有 sudo、Linux 网络命名空间及已有 CI 工具的机器上，使用同一 Rust 工具链，在仓库根目录执行下列命令。

```sh
bash scripts/t20-run.sh target/verification/t20
```

该入口串行重放本次工作。它用独立归档重新构建基线，复用 t19-regression.sh、t18-build.py、check-linux.py、m2_accept.py 和五种 Runtime 的 smoke 脚本。本次实际运行时稳定性与构建有重叠，正式性能计时在两者退出后单独进行。脚本沿用既有 t18-compare.py 的日志标题 RS-T16 save 和文件名 startup-t18.bin。本次生成端为 f49286d 的 Release 程序，另用 t19-startup.py 独立加载实际 RS-T16 归档。哈希见 [compare.sha256](evidence/RS-T20/compare.sha256)。

归档包含代码提交 [870b66a](https://github.com/68593018/Gemini-NOS-RS/commit/870b66a784082e07386eea6a7dbeb733de241900) 的[双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52635861034)。最终提交的哈希与作业结果在推送后才产生，随最终交付回执提供。下列命令在最终提交上以回执复核 V40 并生成完整矩阵。

```sh
ev=docs/reports/evidence/RS-T20
(cd "$ev" && sha256sum -c SHA256SUMS)
python3 scripts/t20-audit.py "$ev"
python3 scripts/t20-matrix.py "$ev" RS-T20-final-CI.json
```

## 归档时的矩阵

|编号|内容|状态|证据|
|---|---|---|---|
|V1|快进及基线核实|PASS|baseline.log t19.json main.json|
|V2|BTreeMap 正式实现|PASS|audit.log storage.rs|
|V3|基础增删改查|PASS|targeted.log|
|V4|替换及删除返回值|PASS|targeted.log|
|V5|非 Clone 借用|PASS|targeted.log|
|V6|Range 边界|PASS|btree-release.log|
|V7|Seek|PASS|btree-release.log|
|V8|Next|PASS|btree-release.log|
|V9|删除游标后继续|PASS|btree-release.log|
|V10|空表及异常区间|PASS|targeted.log|
|V11|泛型读写复用|PASS|targeted.log|
|V12|公共 Reader|PASS|targeted.log|
|V13|OrderedReader|PASS|targeted.log|
|V14|不支持能力拒绝|PASS|targeted.log compile.log|
|V15|唯一 Writer|PASS|compile.log|
|V16|两种后端共存|PASS|targeted.log stability.md|
|V17|同规格跨实例隔离|PASS|targeted.log|
|V18|有界分页|PASS|btree-release.log|
|V19|实时弱一致性|PASS|btree-release.log|
|V20|索引定位和借用|PASS|storage.rs btree-release.log performance.md|
|V21|初始重同步|PASS|targeted.log|
|V22|批量及同键合并|PASS|btree-release.log|
|V23|独立订阅|PASS|targeted.log|
|V24|溢出及回绕|PASS|btree-release.log|
|V25|重同步、取消和退出|PASS|targeted.log|
|V26|后端差分|PASS|targeted.log|
|V27|单线程并发|PASS|soak-current.log perf.jsonl|
|V28|多线程并发|PASS|soak-multi.log perf.jsonl|
|V29|基础性能|PASS|performance.md|
|V30|百万项有序查询|PASS|performance.md perf.jsonl|
|V31|公共 Reader 开销|PASS|performance.md|
|V32|HashMap 历史回归|PASS|historical.jsonl compare.sha256|
|V33|CurrentThread 600 秒|PASS|soak-current.log|
|V34|MultiThread 600 秒|PASS|soak-multi.log|
|V35|原有 114 项回归|PASS|audit.log verify.log|
|V36|16 组独立构建与裁剪|PASS|selections.log trees|
|V37|三路由器两主机|PASS|topology.log|
|V38|启动文件及五种 Runtime|PASS|archive.log startup.log runtime-*.log|
|V39|架构边界、依赖及 unsafe|PASS|audit.log metadata.json|
|V40|最终提交双架构 CI|NOT VERIFIED|归档时尚未推送，最终状态见提交后回执|
