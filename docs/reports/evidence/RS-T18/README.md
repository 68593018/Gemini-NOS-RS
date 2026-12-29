# RS-T18 证据索引

从仓库根目录运行。脚本所需的 sudo、Linux 命名空间、iproute2、ping、setpriv、Rust 工具链与 CI 相同。新旧目录分别指向 b1b9607 与 2fc5fc8 的源码。正式产品文件在 90800c4 和 2fc5fc8 之间没有差异，后者修复验收名称解析并提交对照脚本。

|内容|文件与复核方式|
|---|---|
|分支、工具链及 RS-T17|baseline.log、t17.json。对 rs-t17 的 prototypes、docs/reports/RS-T17* 和 evidence/RS-T17 做 git diff --exit-code|
|依赖|before、after 中的 meta.json 为全 Feature cargo metadata，tree 为全 Workspace 树。*.tree 按 normal,build 选取，文件名描述组合。旧版 model-*.tree、业务树分别使用聚合包的同名 Feature|
|工程统计|inventory.py 接受旧 worktree 路径，按元数据中的相对目录读取两版源码。moves.log 和 migration.patch.gz 来自 git diff -M，范围为 crates、products、tools、Cargo.toml、Cargo.lock|
|构建|before/build、after/build 为首次构建，后者第二次命令受到示例构建的锁等待影响。采用独立目录、各占一个 CPU 的 controlled.log 作对照。build-time.sh 为本机采集命令，使用 /tmp/t16 与 /tmp/e，touch 仅更新入口源文件时间|
|本地回归|verify.log 记录工作区拆分过程中启动的完整验证，开头 Git 状态包含未提交文件。compare-source.py、test-map.py、validate.py 分别复核源码、用例与交付。CI 在干净 checkout 上复跑。results 每行末尾是进程退出码|
|性能|perf.log 记录命令和二进制哈希，memory.log、product.log、cycles-idle.log 含原始 DATA 行。release 行标识版本，/tmp/t16/target/release 为旧版，/tmp/full/release 为新版，内部 variant 字段来自原测量脚本。cycles.log 是另一次含后台编译的测试|
|复测|repeat.sh 的参数为旧 Release 目录、新 Release 目录和输出目录。执行 python3 medians.py memory-repeat interface-repeat 得到 repeat.log。汇总列依次为场景、规模或模式、指标、每版样本数、旧中位数、新中位数、变化百分比|
|CI|ci-52548103326.json 保留首轮失败，ci-52548759894.json 与 artifacts.json 保留复跑作业和制品索引。最终仅文档提交的作业由交付回执引用|

## 构建与兼容性复现

下例在两个源码目录内分别执行前两条命令。后续命令在新版本目录执行，OLD 和 NEW 指向各自 target/release 的绝对路径。Startup 输出选择空闲路径。

```bash
cargo build --workspace --release --all-features --locked
cargo build --workspace --release --all-features --locked --example core-bench --example route-scale
python3 scripts/t18-build.py target/verification/selections
sudo -n python3 -Bu scripts/t18-compare.py "$OLD" "$NEW" startup "$OUT/startup.bin"
python3 -Bu scripts/t18-compare.py "$OLD" "$NEW" memory 7
sudo -n python3 -Bu scripts/t18-compare.py "$OLD" "$NEW" product 5
sudo -n python3 -Bu scripts/t18-compare.py "$OLD" "$NEW" cycles
```

raw-logs.tar.gz 原样保留 route、linux、forwarding、runtime-data、management 五份测试日志。对应的 .log 便于直接查阅，仅去掉行尾空白与文件末尾多余空行。
