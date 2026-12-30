# nos-cli 命令参考 · RS-T14

客户端运行在本机，通过 Unix Domain Socket 访问已启动的管理服务。服务端由 [nos-router](router.md) 组装。请用启动服务的本地用户访问其私有目录。示例路径为调用方约定。

```bash
cargo build --release --locked -p nos-management --features client --bin nos-cli
target/release/nos-cli --socket /run/gemini-nos/router.sock
target/release/nos-cli --socket /run/gemini-nos/router.sock -c "show ip route"
```

命令小写，每行一条，空白分词。交互提示符为 `nos>`，交互错误后可继续输入。一次调用对应一个会话。需要跨行编辑时用同一交互会话或标准输入批量执行。独立的两次 `-c` 调用不共享 Candidate。批量遇到首个错误停止，之前的成功 Commit 仍然有效。退出码 0 表示命令成功，1 表示服务端命令错误，2 表示参数、连接或传输错误。

## 配置 R1 的示例

```bash
target/release/nos-cli --socket /run/gemini-nos/router.sock <<'CLI'
configure terminal
interface lan
 no shutdown
 mtu 1500
 ip address 192.168.1.1/24
 exit
interface link12
 no shutdown
 ip address 10.0.12.1/30
 exit
ip route 192.168.3.0/24 10.0.12.2
show configuration diff
commit
show system status
show ip forwarding differences
save
CLI
```

Commit 返回 Running 版本。接口和路由收敛需要时间。重新查询接口实际状态、候选、FIB 和失败信息，确认后再判断业务可用性。Save 只持久化已提交配置。实际转发还取决于内核转发开关、链路及邻居。

## 系统与会话

|命令|作用|
|---|---|
|`help`、`?`|显示本构建选配的命令|
|`show version`|服务程序包版本|
|`show system status`|Running 版本和启用业务的同步报告|
|`exit`|从接口返回配置模式，再退出则丢弃 Candidate，执行模式下关闭连接|
|`configure terminal`|从当前 Running 开始编辑，已有 Candidate 时拒绝重入|
|`show candidate-config`|本会话编辑内容和基线版本|
|`show running-config`|最新已提交配置|
|`show startup-config`|读取并验证磁盘 Startup，缺失、损坏或不可读时返回错误|
|`show configuration diff`|以当前 Running 为参照，显示 Candidate 新增和移除的配置行及两个版本号|
|`commit`|跨表提交，成功后清空 Candidate 并退出接口上下文。同键冲突保留编辑，可调整后再提交|
|`abort`|丢弃本会话 Candidate 并返回执行模式|
|`rollback`、`rollback VERSION`|回退一版。VERSION 指预期当前 Running 版本。存在未提交修改时先 abort|
|`rollback to VERSION`|按有界历史恢复目标版本内容，有效变更生成新版本|
|`show configuration history`|查询历史边界、记录数和键数|
|`no interface NAME`|删除接口配置意图|
|`save`|保存执行时的 Running，返回实际写入的版本。不会保存 Candidate|

配置输出使用带接口名的逐行摘要，仅用于查看。差异按行集合计算，重复行与顺序变化不单独显示。断开连接即释放未提交的修改。传输失败时，提交或保存可能已经完成，请先核对 Running 或 Startup 版本，避免盲目重试。

## 接口域 · interface

|命令|作用|
|---|---|
|`interface NAME`|在 Candidate 选择接口。名称遵循 Interface 模型，最多 15 字节|
|`ip address IPv4/LEN`|新增 IPv4 地址，保留主机位|
|`no ip address IPv4/LEN`|移除指定配置，实际地址清理由 Interface 所有权控制|
|`mtu N`|设置 MTU，模型校验 68～65535|
|`shutdown`、`no shutdown`|设置 Admin Down 或 Up|
|`show interface`、`show interface NAME`|实际 ifindex、Admin、Oper、MTU、MAC、IPv4 地址和配置应用结果|
|`show ip interface brief`|逐接口单行摘要|
|`show interface status`|同步状态、配置版本、写入与恢复次数、应用结果和失败原因|

执行地址、MTU 或管理状态修改前须选择接口。若实际不存在同名接口，合法配置仍可提交，应用结果会显示 Failed。status 是查询保留字，可在全量输出中查看同名接口。

## 路由域 · route

|命令|作用|
|---|---|
|`ip route PREFIX GATEWAY`|添加 IPv4 静态候选。相同前缀可配多个不同网关，模型没有可配置优先级或显式出接口字段|
|`no ip route PREFIX GATEWAY`|删除指定候选|
|`show ip route`、`show ip route PREFIX`|显示全部或指定优选路径、来源、下一跳、出接口及索引|
|`show ip route candidates`|显示 Selected、NotSelected、Unresolved 或 Configured 和相应原因|
|`show ip route status`|同步状态、RIB 版本、配置与接口表版本|

PREFIX 必须含前缀长度，主机位会被规范化。支持 `0.0.0.0/0` 和 /32。下一跳解析及选路由 Route 完成。

## 转发域 · forwarding

|命令|作用|
|---|---|
|`show ip fib`、`show ip fib PREFIX`|NOS 范围内已确认的 IPv4 单路径，包括来源、网关、接口、表号、协议和 metric。仅覆盖 Linux main 的业务子集|
|`show ip forwarding status`|同步状态、最近失同步原因、关联 RIB 版本、所有权数量、统计、逐前缀应用结果和撤回错误|
|`show ip forwarding failures`|Failed、Conflict 和撤回失败|
|`show ip forwarding differences`|Pending、Failed、Conflict 和撤回失败|

Forwarding 的 Ready 表示完成观察。只有 Installed 表示该项已确认。Lost 时先检查同步原因。各表和报告分别读取，发生并发变更时应复查关联版本。

正式产品的 `show version` 返回产品版本、组装时 Unix 秒、Startup 来源和初始版本。`show system status` 另列当前 Running 版本及 Interface、RIB、Forwarding 状态。检查应用结果还应查询 `show interface status`、`show ip route candidates`、`show ip forwarding failures` 和 `show ip fib`。仅 Save 成功的版本用于冷启动恢复。
