# RS-T11 验收

开发前核对本地 main、origin/main、GitHub main 均为 [68eb14c](https://github.com/68593018/Gemini-NOS-RS/commit/68eb14c16b7c8d703df5945c6614c36ba84d0bc9)，工作区干净。[历史 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52418174445) 与 RS-T10 报告保留，架构审核裁决按 CONDITIONAL READY 记录。实现提交 [5775ada](https://github.com/68593018/Gemini-NOS-RS/commit/5775adafb7f45f9e9c79c94366c2448815f93418) 由 [CI 52421834003](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52421834003) 执行。最终证据归档提交以新的 Run ID 独立核验。

## 复现和证据

```bash
./scripts/verify.sh
cargo test --locked -p nos-network --features route
./scripts/interface-test.sh functional
./scripts/route-test.sh functional
./scripts/route-test.sh stress
cargo run --locked --release -p nos-network --features route --example route-scale
python3 scripts/check-route.py
# 推送后，填入最终成功的 Actions 工作流 ID
python3 scripts/check-route.py "$RUN_ID"
```

check-route.py 验证已归档的原始文件及架构范围，带 ID 时还核对远端和双架构作业。新运行的终端输出可重定向到独立文件。Namespace 测试需 sudo -n、iproute2、ping、timeout 和 CAP_NET_ADMIN 等相应权限。先进入独立 Namespace 再启动程序、打开 socket。脚本配置 Veth 和对端，NOS 的业务地址经配置事务下发。权限不足使作业失败。

[原回归](evidence/RS-T11/baseline.log) · [扩展回归](evidence/RS-T11/regression.log) · [独立 Route](evidence/RS-T11/standalone.log) · [T9 隔离回归](evidence/RS-T11/linux.log) · [T10 独立回归](evidence/RS-T11/interface.log) · [联动测试](evidence/RS-T11/functional.log) · [规模](evidence/RS-T11/scale.log) · [稳定性](evidence/RS-T11/stress.log) · [复测](evidence/RS-T11/stress-repeat.log) · [作业原始数据](evidence/RS-T11/ci.json)

|编号|结果|自动化检查与证据|
|---|---|---|
|V1|PASS|基线 Debug/Release 默认 79、全特性 88，扩展脚本按测试名和次数复核|
|V2|PASS|gateway_validation_and_normalized_duplicates 及真实 RibTable 配对读写|
|V3|PASS|canonical_and_length 校验规范化、/0、/32、/33、反序列化非法长度|
|V4|PASS|check-workspace.py、check-linux.py 核查方向和四种特性图|
|V5|PASS|一个 Candidate 同时提交接口与静态路由，双方读到 v1|
|V6|PASS|分别注入接口非法 MTU 和路由非法网关，两个域与原版本保持不变|
|V7|PASS|取消、回滚、完整保存和重新加载后重建两条 RIB 路由|
|V8|PASS|相同快照无重算，单改 Route 后 Interface 写计数不变|
|V9|PASS|启动后有真实 Ready 空表，统一提交后两条路由|
|V10|PASS|受控 Starting、Lost 时不接受尚未确认的表数据|
|V11|PASS|watch 状态通知驱动，含同一调度轮内 Lost 和 Ready 合并|
|V12|PASS|真实制造 ENOBUFS，Waiting(Lost) 和 RIB 清空|
|V13|PASS|Interface 新订阅完成，恢复两条路由|
|V14|PASS|受控空表 Starting → Ready → Lost，未依赖表写唤醒|
|V15|PASS|192.0.2.1/24 生成 192.0.2.0/24 Connected|
|V16|PASS|同接口添加 192.0.2.4/24，仍只有一个同前缀结果|
|V17|PASS|统一提交管理 Down，直连与静态均撤回，回滚恢复|
|V18|PASS|删除地址导致直连消失|
|V19|PASS|额外接口经事务配置，改名、删除、复用索引 77，无旧路由|
|V20|PASS|静态路由新增、修改网关和清空静态配置|
|V21|PASS|默认路由和 /32 同时可查询|
|V22|PASS|解析 192.0.2.2 的实际 Veth 名称和索引|
|V23|PASS|无直连时保留配置，其他静态前缀不会用于递归解析|
|V24|PASS|接口和地址恢复后重新生效|
|V25|PASS|同目的直连优先，静态返回 NotSelected|
|V26|PASS|反序接口列表结果相同，较小的可达网关胜出|
|V27|PASS|移除首选静态候选后备选接替，受控多直连出口消歧恢复|
|V28|PASS|重复快照、重复行写入无冗余 RIB 变化|
|V29|PASS|快订阅者收到两个目的键并读回|
|V30|PASS|两个独立订阅者，容量 1 溢出并 resync 后与 Query 一致|
|V31|PASS|all、get、statics、report 结构化结果|
|V32|PASS|受控本机、网络、广播、歧义、不可达原因及真实落选结果|
|V33|PASS|单线程连续 100 次提交，按最后网关执行一次选路|
|V34|PASS|原 Interface 停止，RIB 清空，重新注入新表和状态源后恢复|
|V35|PASS|通知未处理时停止，重启读最新配置。负载另含反复启停|
|V36|PASS|两端独立 Namespace，业务地址 ping 对端 2/2，资源清理|
|V37|PASS|静态项在 RIB 时多次读取所有 Linux IPv4 表，只见内核路由。独立 Route 编译图无 Netlink|
|V38|PASS|两轮 ARM64 300 秒真实联动，最终路由与资源核查|
|V39|PASS|内存 100、1000、10000 条静态路由，自动校验每阶段变化项数|
|V40|PASS|ARM64 本机和 ubuntu-24.04-arm 原生作业|
|V41|PASS|ubuntu-24.04 x86_64 原生作业|
|V42|PASS|格式、默认和全特性 Check/Clippy、Debug/Release、文档与 Router 回归|
|V43|PASS|变更路径、禁止依赖、架构文档和 Roadmap 脚本检查并人工复核|
|V44|PASS（实现提交）|最终归档 SHA、工作区及双架构作业另用 check-route.py 带 ID 核实，见最终交付附件|

signals 场景使用真实 Data Core 与受控 watch 数据，规模测试使用内存接口。其余联动由真实 Linux 驱动。历史 T9 自测会在另一个隔离空间验证原有路由访问 API，Route Manager 与 RS-T11 联动不执行 Linux 路由写入。V37 的运行证据是多个时间点内核状态核对，未做系统调用跟踪。

## V42 追加回归发现的测试目录冲突

代码和报告归档后，追加回归在 Platform 的持久化单测创建目录时出现 EEXIST，见[失败记录](evidence/RS-T11/fixture-failure.log)。原夹具使用进程号与系统时间戳，同进程并行测试可能取得相同值。[默认并发复现](evidence/RS-T11/fixture-before.log) 20 轮有 2 轮失败，[单线程对照](evidence/RS-T11/fixture-serial.log) 5 轮均成功。修复只在 #[cfg(test)] 的 Dir::new 为目录名追加进程内原子序号。未更改持久化逻辑、测试断言或并发度。[修复后复测](evidence/RS-T11/fixture-after.log) 使用默认并发度连续 100 轮，每轮 6 项全部通过。check-route.py 对比 Platform 生产代码及原有测试主体。最终全量回归和 V44 以修复提交为准。
