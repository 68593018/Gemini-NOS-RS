# RS-T15.1 Product Runtime 设计

[实现提交](https://github.com/68593018/Gemini-NOS-RS/commit/8bf8ca0bf98f40cfb55c18025a13db754e8be399) · [停机时序](RS-T15.1-root-cause.md) · [测量](RS-T15.1-performance-report.md)

## 部署选择

在原有 nos-router 命令上追加参数。没有新增配置文件格式，切换模式须重启。

|参数|调度器|调度线程|
|---|---|---|
|省略或 `--runtime current`|CurrentThread|主线程驱动，无独立 Worker|
|`--runtime multi --workers 1`|MultiThread|1 个，主线程另计|
|`--runtime multi --workers 2`|MultiThread|2 个|
|`--runtime multi --workers 4`|MultiThread|4 个|
|`--runtime multi` 或追加 `--workers auto`|MultiThread|启动时调用 available_parallelism，读取失败则启动失败|

保留 CurrentThread 默认值以兼容既有小型设备和多实例部署。固定数量允许超配，auto 不承诺独占、物理核数或热插拔跟随。启动日志给出实际选择。重复、缺值、未知值和在 current 下指定 workers 均返回 2。CurrentThread 的 Tokio 统计仍有一个 scheduler_index。线程总数还可能包括短期阻塞池线程。

## 边界与关闭

- [args](../../products/router/src/args.rs) 解析部署参数，[main](../../products/router/src/main.rs) 创建唯一 Runtime。主线程 block_on 产品根 Future，随后在同一 Runtime 验证排空。启用已有 Tokio 的 rt-multi-thread 特性。没有新增依赖、线程池、调度器、线程绑定或 Rust unsafe。
- [Product](../../products/router/src/product.rs) 保留 Interface、Route、Forwarding、Management 的四个 JoinHandle。Tokio 调度业务 Future 和会话，线程名只用于观测。Linux 套接字由所在进程的命名空间创建。实例测试中每个路由器是一个独立 NOS 进程。
- Interface 表、RIB、FIB 仍由各自 Manager 独占写句柄，读侧共享句柄。配置沿用版本冲突检测、历史锁和持久化许可。未改变锁、订阅、选路、下发或 CLI 契约。
- SIGINT、SIGTERM 及意外任务退出共用逆序停止。先关管理入口，再停 Forwarding、Route、Interface。任何 Join 失败仍继续等待其余任务。排空前的瞬时计数单独记录，最终计数必须为零。5 秒仅限制 Join 之后的指标检查，不能保证所有 I/O 和整个进程在 5 秒内完成。默认 Runtime Drop 等待阻塞任务，测试另有进程级超时。
- 指标只在启动、停机输出。Worker busy 时间为调度器忙时，CPU 时间取 Linux 线程 schedstat。多核证明另用外部内核追踪，产品不依赖探针。
