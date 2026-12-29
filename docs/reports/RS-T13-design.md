# RS-T13 本地 Management 设计

## 组成与运行

```text
nos-cli 进程    →    文件系统 UDS    →    Server（NOS 测试进程）
                                           └─ Session × N
                                              ├─ Config<Running>
                                              ├─ Interface Query
                                              ├─ Route Query
                                              └─ Forwarding Query
Running → 接口实际状态 → RIB + 有效性 → Linux 实际确认 → FIB
```

[测试组装](../../tools/management-check.rs)在每台路由器的 Namespace 中显式启用转发、创建 Runtime、Config、三个业务 Manager、业务表、Management 及独立 Socket 路径。各业务仍由原调用方启动及停止。Management 只接收配置中心、Startup 路径及启用的 Query，生产代码不持有业务表写句柄或 Linux Access 对象。

[Server](../../crates/management/src/server.rs)由调用者在现有 Runtime 调用 run，JoinSet 为每个已接纳连接维护一个 Task。限额 1～64，测试为 16，满额直接关闭新连接。连接内顺序执行，响应前已取完业务数据，无公共表锁跨 Socket I/O。每次响应后主动让出执行权。没有每命令分发 Task。仅阻塞文件读写借用调用方 Tokio blocking 池，信号量限一项，其余文件操作返回 busy。大型同步格式化仍占用一次调度时间。

## 传输和本地访问

[报文](../../crates/management/src/transport.rs)由 4 字节大端无符号长度和对应字节数的 UTF-8 JSON 构成。请求 id 为 u64，command 为完整一行，拒绝未知字段。回应回显 id，含 ok、output、error、close、query_ns 和 execute_ns。后两项分别记录业务读取和总命令处理的纳秒数。无可解析请求时错误使用默认 id 0，连接关闭。客户端对返回 ID 作一致性检查。

- 最大请求体 8192 字节，最大响应帧体 8 MiB。命令输出超过 4 MiB 时转为错误。逐帧精确读取，分配前检查长度。非法帧关闭连接，普通命令错误可继续。
- 等首字节 120 秒，收到首字节后整帧 5 秒，写响应 5 秒。客户端连接 5 秒，单次交换 10 秒。传输超时不保证尚未提交。对可能改变状态的操作不自动重放。
- 路径由调用者指定，使用可信路径及本用户私有目录，直接父目录须属进程用户且组及其他用户无权限。文件权限 0600。拒绝已存在的普通文件和符号链接。已存在 Socket 最多探测 200 ms，拒绝连接标记为残留候选，其他结果按活动或不可确认处理，均不自动删除。
- 正常停止取消并等待会话退出，按设备号、inode 和类型核对后尝试删除自身端点。异常进程退出可能残留 Socket。目录检查与删除未提供对同权限恶意路径替换的事务保证。管理通道信任本地用户，不提供远程管理、认证或角色授权。停止不会强制取消已进入系统调用的磁盘操作，清理失败需调用者检查路径。

## 配置与回滚

RS-T11 的 Product 位于测试工具。[Model](../../crates/model/src/lib.rs) 的 Running 沿用该组合方式，按特性包含 Interfaces 和 Routes，整体验证两域。Interface::projected 和 Route::new 继续只读投影同一中心。没有复制权威 Running。[命令处理](../../crates/management/src/cli/config.rs)只调用 Config Center 的 begin、snapshot、commit、rollback、save 和 load。

每连接一个可选 Transaction。进入配置模式复制当前配置，修改在会话内隔离。验证失败保留编辑，基线冲突拒绝覆盖，Config Center 再以快照身份进行最终比较。成功后重建本会话 Candidate，其他连接仍需处理自己的版本冲突。Abort、退出配置或断线会释放编辑。差异按当前 Running 与 Candidate 的配置摘要行集合比较。

一个中心的管理会话必须共享同一个 Management，管理提交和回滚由同一互斥量串行化。仅保留最近一次成功提交之前的一个 Arc 快照及对应提交版本。回滚要求当前版本匹配，可显式指定预期当前版本，拒绝过期或含修改的 Candidate。Config::rollback 生成新版本，成功后清除历史。管理端重绑同一对象可沿用历史，重建对象或进程后不保留。现有 rollback 在内部取最新基线，外部绕过 Management 同时写配置不在该串行保证内。集成实例的配置写入口只有本服务。

CLI 编辑上限为 1024 个接口、每接口 32 个地址、16384 个静态候选。回滚只多持有一份历史模型。每会话另有基线 Arc 和编辑副本，旧会话可延长旧版本生命周期。上限按条目计，内存与会话数、配置量和响应长度相关。调用方应控制预加载模型和磁盘文件大小。Save 调用既有 Startup 原子替换机制，返回真实保存版本。读 Startup 通过 load 校验后只展示，不替换 Running。运行实例与存储路径须匹配，正式启动恢复编排留在 RS-T14。

## 业务查询与编译

- [Interface](../../crates/management/src/cli/interface.rs) 读取 all/get/report，展示实际行及应用错误，包括不存在的配置目标。
- [Route](../../crates/management/src/cli/route.rs) 读取 all/get/statics/report，展示候选决策和版本。命令只解析已有 Prefix 和 StaticRoute。
- [Forwarding](../../crates/management/src/cli/forwarding.rs) 读取 all/get/report，利用同一 Report 的 applications 与 withdrawals 格式化状态、差异和失败。Ready 表示观察已完成，应用结果另查。FIB 只展示已确认 NOS 范围内的 IPv4 单路径。各查询独立，版本相同也不保证跨对象原子读取。
- client 单独构建仅直接使用 Tokio、serde、serde_json，独立进程使用自己的单线程 I/O 驱动。server 基础构建不链接 Network。interface、route、forwarding 各自启用 server、所需模型和 Network 特性。forwarding 内部复用 Network Route，但未选管理 route 时不注册路由命令或注入 Route Query。完整组装选择 interface,route,forwarding。Cargo 会合并同一构建的特性，独立客户端应单独构建。
- [命令参考](../user-guide/cli-reference.md)列出模式和语法。六成员保持不变，后续按业务域拆分 Network 并同步裁剪管理依赖。UDS 只面向本机管理，未建立内部 RPC 或跨板通信。

## 实测组网

[脚本](../../scripts/management-test.py)创建 Host A、R1、R2、R3、Host B。A 和 B 分别为 192.168.1.10/24 和 192.168.3.10/24，网关均为本地 .1。link12/link21 使用 10.0.12.1/30 和 .2，link23/link32 使用 10.0.23.1/30 和 .2。每节点从空配置启动，客户端一次提交接口和相邻下一跳静态路由。脚本只在验证已有 NOS 路径后注入外部冲突，并检查管理停止期间转发仍然有效。
