# Gemini-NOS-RS 配置及管理面设计说明书

业务用 TableSpec 标识强类型配置表，自选符合 Storage 契约的后端。配置目录在 freeze 或 startup 时冻结。只有 ConfigCenter 持有写能力，ConfigTable 提供受实例锁保护的读、编辑和订阅入口。业务模型须有值语义，Key 的相等、哈希与存储索引一致，Entry 的 PartialEq 应覆盖所有配置语义。校验、克隆、比较、序列化和访问回调必须同步、无阻塞、无副作用，不得重入。

## 事务顺序

1. 会话 Candidate 按 Key 保留首次编辑时的 Original 和最后的 Desired。提交在实例写锁内逐项对照当前 Running，先排除幂等项，再检查冲突。跨表校验只读候选叠加后的最终视图。
2. 有效计划预留 Undo 位置及可选历史空间。Data Core 的 upsert 或 remove 返回真实旧值。普通失败按写入逆序恢复，成功才推进统一版本，把旧值移交历史并登记各表订阅。等待者在释放事务锁后被唤醒。
3. 同一读锁内可同时查询 Running、版本和历史元数据。订阅批次可合并或要求 Resync。每张表的跟踪进度独立，跨表读取用 with_running。不可恢复异常封闭实例，唤醒所有等待者。Data Core 的内部版本包含试写和补偿，不用于配置历史或通知。
4. 历史仅保留连续后缀。rollback 在写锁内从最新记录向目标折叠反向增量，使用同一个 execute。版本只增，现存 Candidate 保持逐 Key 冲突语义。

## 持久化边界

配置表全部选择 register_persistent 才能 Save。显式 Save 先取实例 Save 互斥锁，再取事务读锁完成序列化。释放读锁后计算 CRC 并原子替换文件。每个目标路径由一个实例独占。startup 消耗构建器，在空存储上绑定校验规则并恢复。校验成功前禁止通过表句柄读或订阅。恢复文件版本后从空历史开始，订阅者首次执行完整同步。

## RS-T27 业务接入

接口表以接口名索引 Settings。静态路由表以目的网络和网关组成的 StaticRoute 索引单元值。两张表由各自业务选择 BTreeMap。Candidate::update 在一次取值中建立编辑起点。Validation::len 使用表长和本次有效变化计算投影视图大小。显示命令用 Running::for_each 和候选覆盖项按需生成输出。

订阅者先 Resync。next_with 在受保护的读视图内处理 Changed Keys，业务保留用于计算的输入。回调不得做 I/O。返回变化即确认，应用失败后业务需保留待处理意图。接口缺失场景在设备恢复后重试。关闭后退出消费，重新接入需要新订阅和初始同步。Save 在 Tokio 阻塞任务中执行，磁盘许可随闭包存活，Management 退出等待其释放。

旧文件只在转换工具内解析。参见[使用指南](../../user-guide/config-center.md)和[迁移映射](../../reports/RS-T27-migration-report.md)。

## M3 管理面与会话

[Configuration::product → bind](../../../crates/syscomp/management/src/running.rs) 按域调用 register_config 并绑定容量校验。产品历史默认 128 记录、10000 键次，环境变量 NOS_HISTORY_RECORDS、NOS_HISTORY_KEYS 可调。每会话 begin 的 Candidate 在首次编辑键时记录原值，显示叠加实时 Running，未编辑行可变。业务 Handler 调 update，条目规则与提交时集合校验共同生效。按值冲突，ABA 可通过。abort 或断开丢弃未提交编辑。[配置命令](../../../crates/syscomp/management/src/cli/config.rs) 执行 commit、rollback_previous 或指定版本 rollback，超预算事务不可依靠历史恢复。Save 走阻塞操作，断开后已开始的磁盘调用仍可完成。恢复与转换见[操作指南](../../user-guide/config-center.md)。Running 版本先于业务收敛，分别检查应用报告、RIB、FIB 和内核。

[命令库](../../../crates/syscomp/cli/src/lib.rs) 用 Mode、关键字、Param 和 Handler 声明命令。registry 按 feature 注册各 COMMANDS，冲突拒绝。help 按模式，行尾 Tab 或空格加问号请求 complete。完整词匹配后 validate 产生 Value，固定参数最多两个，末个可选。名称补全不访问运行表。会话负责事务，业务 Handler 解构参数并调用 Query。

### 新增一个业务命令

以下为文档示例，在 [Route cli.rs](../../../crates/router/route/src/cli.rs) 增加必填前缀的点查别名。现有 Handler::Show 已处理 Prefix，沿用 Any 和现有注册。完整变更仅需将此元素插入 COMMANDS 数组，生产树未应用。

```rust
Command::new(
    Any,
    &["show", "rib", "entry"],
    &[Param::Prefix],
    "Look up one selected IPv4 prefix",
    Handler::Show,
),
```

解析后复用现有绑定，关键代码如下。

```rust
// crates/syscomp/management/src/cli/mod.rs · registry
#[cfg(feature = "route")]
r.register(nos_route::cli::COMMANDS, Action::Route)?;
```

```rust
// crates/router/route/src/cli.rs · Handler::execute 中的匹配臂
(Show, [Value::Prefix(ip, len)]) => point(q, Prefix::new(*ip, *len)?, ns),
```

```rust
fn point(q: &Query, p: Prefix, ns: &mut u64) -> Output {
    let header = status(q, ns)?;
    let row = timed(ns, || q.get(p)).map_err(|_| "RIB unavailable")?;
    Ok(format!(
        "{header}\n{}",
        row.as_ref().map(path).unwrap_or_else(|| "not found".into())
    ))
}
```

验证设计时对照 show rib entry 192.0.2.0/24 与原点查，覆盖缺参、/33、未知前缀、模式帮助、Tab 和无 route 时命令不可见。该例不增加流式分支。

### 查询与终止

[nos-cli::run](../../../crates/syscomp/management/src/bin/nos-cli.rs) → [Session::serve、Frames::pages](../../../crates/syscomp/management/src/session.rs) → [命令分派](../../../crates/syscomp/management/src/cli/mod.rs) 中 execute 选择无参数 Show/Fib，经 Frames::pages 回调业务 cli::page，进入 RibReader/FibReader::page。带前缀走点查。首批无下界，后续 Excluded(last)，页大小默认 256，业务允许 1–1024。单锁最多观察 size+1，复制前 size 行，以实际末键定位。末键删除仍可继续。已越过的新键可能漏读，后方新键可见，已复制数据可过时，首帧版本不覆盖后页。

```mermaid
sequenceDiagram
 Client->>Session: UDS 长度与 JSON 请求
 Session->>CLI: resolve 和 validate
 CLI->>Frames: pages
 loop 同 id 直到终帧
 Frames->>Query: 业务 page 检查状态并读取后继
 Query->>Table: 单页读锁
 Table-->>Query: 释放锁并返回自有行及末键
 Query-->>Frames: 格式化正文和 next
 alt 有后继
 Frames-->>Client: more=true 等待写完成再 yield
 else 完成或业务失败
 Frames-->>Session: 末批或错误
 Session-->>Client: 终帧
 end
 Client->>Client: 逐帧检查并刷新
 end
```

[transport](../../../crates/syscomp/management/src/transport.rs) 采用 4 字节大端长度，请求 8192 B，响应帧 8 MiB。写等待形成背压，写失败或 5 秒超时直接结束，断开到下次写失败可短暂预读。业务错误用同 id 失败终帧，已有输出不撤回。客户端逐帧 10 秒，拒绝错 id、残帧和缺终帧。新版可读旧单帧，旧客户端可能忽略 more，须配套升级。详见[兼容性](../../reports/RS-T33-cli-streaming-design.md)。
