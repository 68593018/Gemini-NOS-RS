# RS-T19 · 实例级公共表目录

```text
可信实例 A                                     可信实例 B
业务所有者 ── create* ──→ Tables A               Tables B
    ↑ 唯一 Writer        ├─ 实例标记 Arc<()>     独立标记、独立同名表
消费者 ── require* ─────→ ├─ 需求列表             拒绝 A 的 Request
    ↑ Request            └─ NAME → TypeId + 各能力只读视图
    │                          │ prepare(self)
    └──────── reader(request) ← Prepared
                  ↓
              缓存 Reader ──→ 表
```

初始化允许先声明再创建。每个实例新建 Tables，私有表继续使用 Table 和 share_table。以下顺序以满足公共表约束的具体 TableSpec 为例。

```rust
let mut tables = Tables::new();
let need = tables.require::<Rows>();
let writer = tables.create::<Rows>()?;
let prepared = tables.prepare()?; // 上层统一处理 Vec<DirectoryError>
let reader = prepared.reader(&need)?;
drop(prepared);
```

调用者分别处理创建和取句柄的单个错误与准备阶段的错误集合。初始化失败时释放未启动实例及其所有者持有的 Writer。prepare 消费目录，不支持热替换。create_with 只导出 Basic，即使后端还支持其他能力。扩展注册方式见[指南](RS-T19-storage-interface.md)。消费者按需使用 require_ordered 或 require_prefix，得到不同类型的 Request。

|时机|检查和处理|
|---|---|
|注册|同名同规格 Duplicate，同名异型 WrongSpec，拒绝覆盖。成功时仅由 share_table 签发一次 Writer|
|准备|按声明顺序收集 Missing、WrongSpec、Unsupported。失败无 Prepared|
|启动|Arc 指针不同返回 WrongInstance。Request 持有标记，避免销毁后地址重用。名称和能力定位后安全向下转换，复制只读句柄|
|运行|无目录访问、Any 操作或二次身份检查。目录释放不影响已缓存句柄。Writer 退出后仍可读取最后数据，不能补发写权|

需求仅表达依赖。实例内无 ACL，无全局注册表，无业务对象管理。业务可以自行另建私有表，其数据与已注册表隔离。
