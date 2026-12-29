# RS-T15.1 验证矩阵

[原始目录](evidence/RS-T15.1/) 中日志按下表文件名查阅。DATA 行为 JSON。历史负例与预跑日志不进入正式通过数。

|编号|状态|证据与边界|
|---|---|---|
|V1|PASS|[根因](RS-T15.1-root-cause.md)，repro.log 复现 24/100，unit.log 包含确定性正反例|
|V2|PASS|verify-router.log 与 smoke.log，默认及显式 current|
|V3|PASS|router-1、router-2、router-4、router-auto 四份完整 functional 日志|
|V4|PASS|runtime_modes、smoke.log 的启动参数与实际线程，auto 在本机为 2|
|V5|PASS|[两次真实业务追踪](RS-T15.1-performance-report.md)，不同 Worker 在两核同时执行。四物理核并行 NOT VERIFIED|
|V6|PASS|verify.log 的批处理、毒化、锁及订阅测试，data.log 五模式共 25 个单写四读进程|
|V7|PASS|配置验证、冲突、持久化、Rollback，见 verify.log、management.log 和 router-*.log|
|V8|PASS|interface.log，network.log 四次真实事件积压恢复，耗时 116～168 ms|
|V9|PASS|route.log，含 Interface 订阅溢出和重建|
|V10|PASS|forwarding.log，含 RIB 增量订阅、溢出恢复及内核清理，check.log 校验|
|V11|PASS|management.log 16 会话上限与超时，cli.csv 查询并发 1、4、8、16|
|V12|PASS|五模式三路由器两主机双向 Ping，配置回滚、保存、重启及业务恢复|
|V13|PASS|network.log 双 Worker 三跳拓扑 TCP 11380 Mbit/s、UDP 99.93 Mbit/s，UDP 收端 0% 丢包。直连对照丢包 0.53%|
|V14|PASS|[性能](RS-T15.1-performance-report.md)，15 组正式运行、60 组 CLI 统计，4 Worker 为双核超配|
|V15|PASS|perf-*.log 末尾 instances，三进程并发启动、互通、并发查询及停止|
|V16|PASS|life*.log 500 轮均完成 Join、remaining_tasks=0 和同步销毁|
|V17|PASS|五模式均有真实提交、路由插入和事件丢失探针命中，另含 SIGINT、SIGTERM、活跃会话及 Save 竞争|
|V18|PASS|[稳定性](RS-T15.1-stability-report.md)，soak2.log 与 soakauto.log 各满 1800 秒|
|V19|PASS|check-runtime.log 的任务和资源统计，限定在测量周期内|
|V20|PASS|[实现 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52474639499) 与 [工具定版 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52475366908)，两架构均成功，ci-*.json 保留各步骤|
|V21|PASS|verify.log 中四个组合均 102 通过，保留原有 79 / 99 项。Linux、Interface、Route、Forwarding、Management、Router 的 functional 全通过|
|V22|PASS|复跑命令如下，三轮性能、两次并行观测和两架构冒烟。预跑解析和会话错误均保留并已复测|
|V23|PASS|verify.log 的 check-workspace、check-linux、fmt、Clippy 和 feature 组合，业务 Crate 和 Cargo.lock 无改动|
|V24|PASS|[交付记录](RS-T15.1-summary.md)，代码、工具、日志、报告同库归档，最终提交 SHA 见 Git 回执|

## 复跑

在仓库根目录使用 Rust stable、Linux iproute2、ping、iperf3、可用 sudo 和独立 netns。追踪另需 nm、内核跟踪权限、bpftrace（本次 0.25.0）、未剥离符号及 fib_table_insert。生命周期脚本中 bpftrace 的 --unsafe 选项仅允许探针向本次测试 PID 发 SIGTERM。没有 Rust unsafe。若探针或符号不可用，不能将该场景计为通过。完整旧版实验需包含 365667d 的 Git 历史。

```bash
source "$HOME/.cargo/env"
scripts/verify.sh
for x in linux interface route forwarding management; do scripts/$x-test.sh functional; done
scripts/verify-router.sh functional
for m in 1 2 4 auto; do
  sudo python3 -Bu -c 'import sys; sys.path.insert(0,"scripts"); import runtime_lab, verify_router; runtime_lab.configure(sys.argv.pop()); verify_router.main()' functional "$m"
done
python3 scripts/perf_build.py runtime
sudo python3 -Bu scripts/runtime_repro.py
cargo test --locked --release -p nos-router -- --nocapture
python3 -B scripts/runtime_data.py
for case in smoke network parallel lifecycle performance soak; do
  scripts/verify-runtime.sh "$case"
done
```

每次 verify-runtime.sh 创建独立 target/verification/runtime-* 目录。performance 调用 runtime_stats.py 生成 CSV。将 lifecycle 的 life*.log 与 soak 的 soak*.log 放入同一个结果目录后使用 runtime_check.py 检查。复核归档可执行下列命令。

```bash
d=docs/reports/evidence/RS-T15.1
python3 -B scripts/runtime_stats.py "$d"
python3 -B scripts/runtime_check.py "$d"
python3 scripts/check-forwarding.py "$d/forwarding.log"
python3 scripts/check-management.py "$d/management.log"
```
