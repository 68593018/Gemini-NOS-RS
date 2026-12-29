# RS-T19 · 兼容性与回归方法

## 源码边界

[审计](evidence/RS-T19/audit.log)以 5b8bb7f 为基准。crates 和 products 的 src 下 Rust 物理行（含内联测试）6,433 → 7,158，行首 pub 声明（含再导出，非独立 API 数）317 → 365。净增 725 行中，49 行是 shared.rs 的测试，其余 676 行含注释、导出、契约与实现。另增加集成测试 651 行，三个示例入口合计 279 行，独立测量工具另计。详见 [源码差分](evidence/RS-T19/source-lines.tsv)。

工作区仍为十个成员。全部 Cargo 清单和锁文件不变，外部锁定包版本数 44 → 44。Contract 没有外部依赖，Platform 只依赖 Contract 及原有外部库。无新增 unsafe。依赖闭包见 [16 组编译](evidence/RS-T19/selections.log)、[实际树](evidence/RS-T19/trees)与 [元数据](evidence/RS-T19/metadata.json)。

原 Storage、表、读写句柄的源码原样保留，订阅文件去掉新增适配段与基线逐字相同。Contract 仅更新 NAME 说明并增加 PrefixKey。Config、Interface、Route、Forwarding、Management、Router、业务 Model 及原型未改。显式传递泛型 Reader、HashMap、原 CLI 与业务生命周期继续使用。

## 回归与证据

- [基线](evidence/RS-T19/before-test.log)全功能 102 项。[正式验证](evidence/RS-T19/verify.log)保留原 check-linux.py 逐项比对。新增 public_tables 七项、capabilities 四项、回绕单测一项，计 114 项。编译控制和错误码验证另计。
- [差分](evidence/RS-T19/public-test.log)对照相同操作下公共表与独立泛型表的订阅及期望状态，1,000 轮结束版本 4,455，溢出 91 次。另有并发读、批量、注销、重同步和真实唤醒测试。
- [组网](evidence/RS-T19/topology.log)及各域 Linux Namespace 日志与五种 Runtime 日志由[回归入口](../../scripts/t19-regression.sh)串行收集。每项成功后才登记到 [results](evidence/RS-T19/results)。
- [Startup 对照](evidence/RS-T19/startup.log)调用既有 t18-compare.py，脚本固定打印 RS-T16 save，本轮生成端实际为 /tmp/t19old 下的 RS-T18 Release。另用 [T16 实物](evidence/RS-T18/startup.bin)启动新二进制，检查配置、RIB、FIB、内核和原文件不变，见 [archive.log](evidence/RS-T19/archive.log)。

## 重放

在 Linux 测试机准备两个版本的 Release 二进制和既有 CI 工具，仓库根目录执行下列命令。性能测试期间保持主机空闲。sudo、网络命名空间和 bpftrace 用于系统级验证。

```sh
out=target/verification/t19
mkdir -p "$out"
python3 scripts/t19-audit.py >"$out/audit.log"
python3 scripts/t19-compile.py >"$out/compile.log" 2>&1
scripts/t19-regression.sh "$out" /path/to/t18/release
bash scripts/t19-soak.sh "$out"
scripts/t19-perf.sh "$out"
python3 scripts/t19-tables.py "$out"
```

scripts/t19-matrix.py 针对本次归档核对指定提交、CI 作业与本机日志。历史基线和 GitHub 作业记录须使用本次归档。CI 在两个架构运行功能矩阵、16 组裁剪、编译反例和既有 Release 快测。600 秒负载、分配探针与完整对照由 ARM64 测试机执行。

[两代 Startup 哈希](evidence/RS-T19/startup.sha256)相同。真实拓扑验证包括双向 Ping、每方向 65,536 字节 TCP、双向 UDP、静态路由及链路恢复、外部路由保留。
