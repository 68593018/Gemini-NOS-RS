# RS-T17 验收与复现

分支 `rs-t17`。2026-12-29 开始时本地与远端 main 均为 [b1b9607533990d139d96be11f864a15f2836ad94](https://github.com/68593018/Gemini-NOS-RS/commit/b1b9607533990d139d96be11f864a15f2836ad94)。[最终原型提交 ca291afd75eb49d9c1f1c61454a59ce0ed3e589e](https://github.com/68593018/Gemini-NOS-RS/commit/ca291afd75eb49d9c1f1c61454a59ce0ed3e589e) 对应 [CI 52491001649](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52491001649)。其后的报告归档提交仅增加文档和证据。归档 SHA 和推送触发的 CI 见最终交付回执，也可按文末命令解析。

[本机基线](evidence/RS-T17/base.log) 为 Linux aarch64、Neoverse-N1 两核、rustc 1.101.0、Cargo 1.101.0、Python 3.14.4。GitHub 原生 ubuntu-24.04-arm 与 ubuntu-24.04 各自执行工作区测试、进程与失败测试、真实 CPU 负载、两模式测量及离线编译矩阵。[步骤与结论](evidence/RS-T17/ci-52491001649.json) · [工件索引](evidence/RS-T17/artifacts.json)。原生 runner 的环境、原始输出与 SHA 在 GitHub 工件中，受服务保留期限制。本地双目标依赖树只作辅助分析。

初次 [52489941839](evidence/RS-T17/ci-52489941839.json) 两端在组合检查中失败，原始错误原因未确认。显式安装 stable 工具链并拆分诊断后 [52490595269](evidence/RS-T17/ci-52490595269.json) 通过，随后加入 OrderedRequest 的最终原型再次通过。初版构建脚本测试因 stderr 引号转义误判，改为解析错误字符串后重跑。早期数据保留在 pilot，最终判定使用 final、workspace.log、regression 及最终原型 CI。

## 验收矩阵

下表路径相对 [证据目录](evidence/RS-T17/)。PASS 限于列明的实际场景。

|编号|结果|核对内容与证据|
|---|---|---|
|V1|PASS|base.log 初始工作区干净，六个生产成员，远端 main 同 SHA|
|V2|PASS|audit.log 生产 crates、products、脚本、根清单和锁文件无差异，原型独立锁文件|
|V3|PASS|final/build.log 直接依赖变化与 tree、compiler-artifact、进程一致|
|V4|PASS|生成代码和运行日志识别提供入口的包，跳过普通 Model|
|V5|PASS|audit.log 两产品 main.rs、build.rs 逐字相同|
|V6|PASS|仅切换清单项即可改变实际入口，测试期望列表不参与生成|
|V7|PASS|可选 Forwarding 在关闭默认特性时缺席|
|V8|PASS|显式开启 dataplane 后重新出现，恢复默认后仍仅初始化一次|
|V9|PASS|selection 改 another_name 再恢复，三次 Route 均正常|
|V10|PASS|Linux 的 View 入选，Windows 条件排除，未运行 Windows|
|V11|PASS|已缓存依赖下离线构建，重复构建无新编译项，改依赖正确重生成|
|V12|PASS|Debug、Release、ThinLTO 均执行，thin 检查 show fib 字符串|
|V13|PASS|ci-52491001649.json 两个原生 runner 实际运行全部步骤|
|V14|PASS|Interface 写句柄、Route State、Forwarding 元组均进入任务|
|V15|PASS|View 只注册配置及 CLI，无 Start 或 join|
|V16|PASS|final/process.jsonl 核对所有 Init 在 prepare 前，Start 在其后|
|V17|PASS|注入 Route Init 错误，无任务残留。workspace.log 覆盖准备失败引用释放|
|V18|PASS|Forwarding 启动失败，Route 和 Interface 逆序回收|
|V19|PASS|Interface 提前返回 Err，进程报告错误，所有已启任务 join|
|V20|PASS|两种信号，反序 join，remaining=0，正常进程退出|
|V21|PASS|workspace.log 两种 Storage 与同一 TableSpec 强类型读写|
|V22|PASS|实例请求获取 Reader，销毁目录后继续观察更新|
|V23|PASS|同一套 exercise 对两种后端通过|
|V24|PASS|HashMap 有序请求失败，树按升序遍历，普通请求编译反例通过|
|V25|PASS|首次发出唯一 Writer，退出前后均拒绝二次创建|
|V26|PASS|同名异型、重复注册、移除直接 Interface 后缺表均报错|
|V27|PASS|增量、溢出、Resync、删除、Closed 和最后状态读取|
|V28|PASS|私有 Map 留在本地，申请同名未注册表失败|
|V29|PASS|跨实例请求 WrongInstance，独立值隔离，另有 16 实例验证|
|V30|PASS|Edge、Full 与关闭 dataplane 的 Full 按预期运行|
|V31|PASS|按 -p 单独构建核对普通依赖树和编译事件。传递依赖仍可编译但不自动 Init|
|V32|PASS|final/parallel.log 两个 Worker 合计 1.246 核，另见未达标样本说明|
|V33|PASS|final/bench.csv 两种模式各 17 组，逐组六对。表示完成对照，未设等价阈值|
|V34|PASS|final/process.jsonl 两产品 × 两模式 × 100 轮，另有六次故障|
|V35|PASS|final/soak.jsonl 两种模式同时运行满 600 秒，核对进度、退出及资源|
|V36|PASS|[生产回归](RS-T17-regression.md) 与历史校验，未将 T16 未决事项改判|
|V37|PASS|audit.log 原型锁文件 22 个第三方包版本及校验和全部包含于生产锁文件的 44 个版本中，许可证取自 metadata|

**NOT VERIFIED** 包括 Windows 实机、跨目标别名冲突、多版本 links 共存、独立 ACL、阻塞任务的强制收尾、真实部署吞吐等价、真实内核删除拒绝。声明式宏与链接方案仅做技术比较。

## 复现

在 Linux 上准备 stable Rust、Python 3.11+ 和 binutils。在独立检出中运行，产物写入临时目录。

```bash
set -euo pipefail
git rev-parse HEAD
cd prototypes/rs-t17
out=$(mktemp -d)
cargo fetch --locked
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets -- -D warnings
cargo test --workspace --locked --offline
cargo build --locked --offline --release -p lab-full -p lab-edge -p lab-measure
python3 -Bu tests/build.py >"$out/build.log" 2>&1
python3 -Bu tests/process.py 100 >"$out/process.jsonl"
target/release/parallel multi-2
python3 -Bu tests/bench.py "$out"
python3 -Bu tests/process.py soak >"$out/soak.jsonl"
python3 -Bu tests/summarize.py "$out"
for arch in aarch64 x86_64; do
  for product in edge full; do
    cargo tree --offline --locked -p lab-$product --target "$arch-unknown-linux-gnu" --edges normal,build
  done
done
cargo metadata --offline --locked --format-version 1 >"$out/metadata.json"
cd ../..
(cd docs/reports/evidence/RS-T17 && sha256sum -c SHA256SUMS)
git diff --exit-code b1b9607 HEAD -- crates products Cargo.toml Cargo.lock scripts
archive=$(git log -1 --format=%H -- docs/reports/RS-T17-summary.md)
echo "$archive"
curl -fsSL "https://api.github.com/repos/68593018/Gemini-NOS-RS/actions/runs?head_sha=$archive"
```
