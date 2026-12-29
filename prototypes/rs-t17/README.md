# RS-T17 · 独立原型复验

本轮 [V1～V37 验收矩阵](evidence/matrix.md)全部通过。正式结论为 CONDITIONAL READY，见[交付摘要](../../docs/reports/RS-T17-summary.md)及[证据索引](../../docs/reports/RS-T17-verification.md)。1K、10K 公共借用的等效吞吐下降均超过 10%，具体口径见[性能报告](../../docs/reports/RS-T17-performance-report.md)。

## 基线

本次 fetch 核实 main 为 `b1b9607533990d139d96be11f864a15f2836ad94`，远端已有 rs-t17，起点为 `483bc3d79d453bf8747ea25f5cb4f1b48f6e7dd7`，保留已有四次提交。RS-T16 [验收报告](../../docs/reports/RS-T16-verification.md)有 25 项通过，[阶段结论](../../docs/reports/RS-T16-summary.md)为 CONDITIONAL READY。重新校验归档摘要、提交祖先关系、报告引用的 CI、main 与原分支的原生双架构任务，见[基线日志](evidence/baseline.log)。本轮代码不能沿用原分支 CI 的通过状态。

本地 Linux ARM64 按生产 Verify 工作流执行[回归](evidence/regression.log)，包括默认及全特性 Debug/Release、Linux、Interface、Route、Forwarding、Management、Router、M2 真实拓扑、五种 Runtime 和性能 quick。原型有单独的 workspace、锁文件与 target，只读依赖生产 nos-platform 的公开类型和基准实现。所有新增实现及本轮证据均在本目录。

## 复验

在本目录使用 Linux、stable Rust、Python 3.11+、curl、binutils。完整生产回归还需要生产脚本要求的网络命名空间环境和非交互 sudo。首次下载依赖和查询 GitHub 需要网络。生成器不依赖 Python，装配试验在预取后离线运行。

```bash
cargo fetch --locked
python3 -Bu tests/verify.py target/acceptance-$(date +%s)
(cd evidence && sha256sum -c SHA256SUMS)
```

运行器要求新的输出目录，顺序运行测试并记录命令输出、CSV、JSONL、校验清单和矩阵。退出码 0 表示全通过，1 表示有失败，2 表示仍有未验证项。分步运行时可按 [verify.py](tests/verify.py) 中的命令采集，最后执行 `python3 -Bu tests/verify.py --report evidence` 汇总。本次采用分步采集。仅汇总不会重跑测试，需先检查证据完整性。CI 核对要求原型源码干净、当前 HEAD 对应 GitHub 原型工作流的两个原生 job 均成功。本地报告中的 CI 仅指这一工作流覆盖的步骤。

## 装配与边界

|方案|入口来源|适用性|
|---|---|---|
|A 声明式宏|显式调用点提供路径及 cfg|可生成强类型局部变量，无法自行枚举 Cargo 已选的直接依赖，需要同步清单|
|B Rust 构建期生成|直接 normal 依赖的 links 标记|本轮实现。Cargo 决定功能选择，rustc 检查生成代码和异构状态|
|C 链接期静态注册|链接段中的静态记录|需另行解决未引用库、LTO 保留、间接依赖误收集、异构状态及顺序，未做实测|

业务包以共享 [announce.rs](announce.rs) 发布 cargo::metadata。产品 [build.rs](edge/build.rs) 只调用 [nos-build](build/src/lib.rs)。生成器使用 DEP_*_T17_PATH 作为已启用候选，通过 toml 解析产品、workspace 和候选清单，解析别名并校验入口。toml 是新增的直接构建依赖。无递归 Cargo、动态加载、运行期 links 标识或业务对象目录。相同输入按确定顺序生成 OUT_DIR/assembly.rs。

* Edge 直接选择 Interface、Route 和普通 Model。Full 在 Linux 默认增加 Forwarding 与只 Init 的 PlatformView，关闭默认特性去掉 Forwarding。产品源码和 build.rs 逐字相同。
* View 依赖 Interface。临时删除 Full 的直接 Interface 时，它仍参与编译，Product 收不到间接标记，Prepare 因缺表失败。未声明标记的库没有入口。
* 仅支持本布局下可信本地包、默认 lib 名和每包唯一的依赖拼写。Cargo 负责 cfg、Feature、optional 选择。Linux 条件启用及 Windows 条件排除已测，未在 Windows 运行。同包跨目标有多个别名时明确拒绝歧义。重复 links 由 Cargo 拒绝。离线要求有缓存。LTO 实测 ThinLTO。
* 可复用 Cargo 直接边发现入口，但 View 对 Interface 的编译依赖不等同于清理依赖。Route 与 Forwarding 各只依赖公共模型，没有相互编译边。为这两处资源关系在包内声明 after，生成器仅对已选入口拓扑排序，名称只用于打破平局。环在构建时拒绝，未选前驱交给 Prepare 检查。没有另一份产品业务清单。

[构建实录](evidence/build.log)含未选包的 tree 与编译事件断言、改名、元数据变更、重复构建、生成文件逐字比较和负例。测试脚本调试时曾假设旧版 Cargo 的输出路径和下划线二进制名，已改为匹配嵌套输出目录和实际 lab-full 名，随后重新执行完整矩阵。

## 数据访问

[目录](platform/src/data.rs)按实例持有名称、TypeId、擦除的只读能力和需求。Prepare 消费 Tables，检查类型和能力，返回冻结目录。请求凭 Weak 校验实例，读取方只获取一次 Arc，后续查询不查目录。require 只声明依赖。Writer 由创建者独占，可显式传递 Reader，业务私有 Map 不注册。开放读取限同一可信实例，未引入 ACL。对含内部可变性的 Entry，字段语义仍由模型作者负责。

[原型内核](platform/src/core.rs)复用 M1 的 Storage、TableSpec、Poisoned 和通知类型，单独实现单次写入与订阅，未迁移 M1 批写、写入优化或完整故障恢复。HashMap 和 Tree 均支持基础操作。Ordered 只由 BTreeMap 签发，seek 含当前键，next 和 page 用排除下界寻找后继，删除游标后仍适用。每页通过 range 和 take 限量投影，复杂度 O(log n + 页长)，两页之间允许变化。没有跨页一致快照。PrefixStorage 只验证接口及静态能力边界，未实现 Trie。

借用回调同步返回独立结果，不要求 Entry 可 Clone。类型系统拒绝借用逃逸或将引用带入 await。短回调禁止阻塞、重入同表或做 CLI 输出，这部分需靠调用方遵守。订阅按不同 key 限容，重复 key 合并。写入与版本、待取集合在同一写锁下更新，溢出或回绕持续要求 Resync。快照遍历完成后在同一读锁内确认版本并清空集合。单消费者 Notify 保存唤醒许可，取消等待不会提前消费。Writer 退出先排空有效变化，随后 Closed。订阅释放后弱引用在下次注册、写入或关闭时清扫。并发测试校验 20,000 次写入的确认边界。见[测试日志](evidence/workspace.log)。

## 生命周期与停止

Init 阶段建立表和请求。Prepare 成功后才逐个 Start。Interface 定时发布序号，Route 按通知计算两倍值，Forwarding 再加一。ready 只表示启动完成，Full 测试另等到 fib writes。View 声明查询项，无长期任务。

生成代码保留局部停止通道和 JoinHandle。SIGINT、SIGTERM 或每 20 ms 检测到关键任务提前结束时，按 Forwarding、Route、Interface 顺序发停止并 join。部分 Start 失败只回收已启动任务。产品级 LAB_STOP_MS 默认 2000，各任务共享绝对截止时间，超时报出名称、尝试 Abort 并等待取消结果。失败仍继续处理其他句柄，销毁 Runtime 后记录剩余数。

[故障实录](evidence/stop.jsonl)中期限设为 100 ms。异步挂起可取消，产品报告失败。阻塞负例将工作送到 spawn_blocking，外层异步任务取消后，已开始的阻塞线程仍令 Runtime 销毁等待。两个独立子进程均由外部超时强杀，cleanup=false。期限约束协作式停止，无法提供不可抢占代码的进程内硬时限。

## 实测与取舍

[环境与 Rust 测试](evidence/workspace.log)显示 ARM64 Linux、rustc 1.101.0。本轮 10 项集成测试、10 个编译反例通过。另用同一串 300 轮写入、删除、重复删除和溢出，逐次对照生产 M1 与原型的变化键、版本、快照及关闭状态。该对照仅覆盖原型支持的单次写路径。

### Reader 与订阅

[三组对照](evidence/compare.csv)采用 Release，首轮预热，后六轮轮换路径取中位数。每格为 current / multi-2 的 ns/次。每轮每条路径执行 50 万次相同键序列，校验和一致。Entry 为 8 个 u64 的 Vec，借用只读首字段，Clone 复制整项。用户给出的列表在 100K 之后截断，这里沿用原型的 1M 作为额外样本。

|表项|A 生产 M1 直接泛型|B 公共借用|C 公共 Clone|
|---:|---:|---:|---:|
|1K|32.5 / 32.6|38.5 / 38.1|52.3 / 52.6|
|10K|52.4 / 53.4|59.8 / 61.3|99.9 / 100.3|
|100K|179.1 / 172.1|186.5 / 187.0|212.8 / 215.2|
|1M|296.8 / 294.8|303.2 / 300.2|314.0 / 317.0|

A 和 B 使用不同内核与独立 HashMap，因此差值还包含布局和哈希种子影响。B 和 C 使用同一张表。四档中位数都支持优先使用投影式借用。运行在两种 Runtime 的点查本身是串行的，不能据此推算多核吞吐。

每轮 10 万次写入后立即提取变化，逐次检查版本与键。直接泛型 M1 为 224.1 / 221.1 ns，M1 经动态接口且每次装箱 Future 为 241.1 / 242.6 ns，原型的独立 Subscription 为 192.0 / 187.7 ns。前两组隔离了动态分派和装箱的合计开销。第三组还改变了同步与发布实现，不能把全部差异归因于消除装箱。等待路径仍需为变化集合等分配内存。此测量不反映停放后唤醒延迟。

### 构建、内存与并行

* 在独立临时 target，nos-build 离线 Debug 首次含依赖 4.105 s，仅清理工具后 0.644 s，无改动 0.050 s。Full 无改动 0.062 s，改别名后 0.828 s，含 Cargo 及重新链接。构建均为单次墙钟样本。
* [同内核对照](evidence/bench.csv)覆盖 1、10、100 表，16 实例，1、4、8、16 个读者与一个写者。current 下 100 表创建及释放从 10.2 μs 增到 33.7 μs。100K 表项时直接复制句柄 14.2 ns，目录取 Reader 51.3 ns，支持在 Start 缓存句柄。混合项为整组墙钟时间除以写入数，包含并发读工作。两种路径的订阅在此组共用同一原型内核。
* [进程统计](evidence/summary.log)按每产品每模式 100 次记录。Edge / Full 的 RSS 中位数在 current 下为 2368 / 2432 KiB，multi-2 下为 6620 / 6684 KiB。Edge 等到启动，Full 等到第一条 FIB，两者就绪时间口径不同。采样包含进程调度和轮询开销。
* [双 Worker](evidence/parallel.log)在两个独立线程执行查询，合计 CPU 5.783 s、墙钟 3.020 s，约 1.915 核。仅说明该机器上可以并行。持续运行的两台 Full 实例与其他本地检查有重叠，未隔离 CPU。
* 复查时在本目录执行 `sha256sum -c evidence/sources.sha256` 对照本轮原型输入。历史归档与本次实测分别保留。当前结果支持在受控产品布局继续验证，不构成生产迁移或无条件 READY 结论。
