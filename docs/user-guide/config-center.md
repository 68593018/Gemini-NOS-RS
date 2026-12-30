# 使用配置表历史和 Startup

运行 `cargo run --release --locked -p nos-platform --example t26`。完整示例见 [t26.rs](../../crates/platform/examples/t26.rs)，使用 HashMap、BTreeMap 和元组 Key，文件位于独立临时目录。

## 初始化

1. 构造 ConfigTables，在冻结之前调用 `history_limits(HistoryLimits { records: 64, keys: 4096 })`。这是示例值。默认关闭，任一上限为 0 也关闭。
2. 给每张表定义唯一、稳定的 TableSpec::NAME。需要持久化时统一用 register_persistent 注册空存储。Key 与 Entry 要可无损地通过 serde_json 往返。校验函数对 None 也要检查 Key。仅用内存时仍可用 register 和 freeze。
3. 调用 `tables.startup(path, |init| { /* 绑定规则 */ Ok(()) })`。在闭包里用 init.table 生成校验需要的句柄，通过 init.add_validator 注册规则，同时检查引用两端的变化。文件缺失会校验空配置。损坏、表集合变化或校验失败应停止启动并保留现场。
4. 成功后用 center.table 缓存句柄。每个订阅先处理 ResyncRequired，成功 resync 后再消费 Changes。取批即确认，业务失败要自行重新同步。

## 运行

```rust
let mut tx = center.begin();
tx.edit(&ports, (1, 7), Some("eth7".to_owned()))?;
let result = center.commit(&mut tx)?;
let (range, record) = center.with_running(|v| {
    Ok((v.history(), v.commit_info(result.version)))
})?;
```

oldest_target 是能回到的最早状态。能查询元数据的记录范围为 (oldest_target, current]。调用 `center.rollback(target)` 时以执行瞬间的本实例历史为准。查询后可能发生淘汰，收到 HistoryUnavailable 应重新查询。changed 为零表示没有发布新版本。提交失败的 Candidate 可修改或取消，Rollback 不会替会话修改它。

## 保存和故障

在读写作用域外显式调用 `center.save(path)`，返回文件对应的版本。同步调用会阻塞调用者，业务自行选择调用上下文。Product 须保证 Startup 目录可信且目标归属唯一。DirectorySync 表示新文件已可见，掉电耐久性未知。保留错误，检查文件系统后可显式重新保存最新配置。Unavailable 或不可恢复事务故障要求隔离该实例，重新创建并从已核实的 Startup 启动。内存历史和未保存的修改不会跨重启保留。
