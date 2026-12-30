# RS-T26 设计及复用分析

## 已有路径

旧 config/mod.rs 的 Config<C> 通过 watch 保存 Arc<Snapshot<C>>。begin 复制整个 C，提交检查基准对象身份，rollback 复制既有快照并再次提交。旧 persistence.rs 路径保留格式 1 和原有 API。本次抽出 unpack、replace，复用 StartupError、CRC-32、临时文件与目录同步。T23 至 T25 的脚本分别核对原基线和抽取后文件的精确 Git blob，见 tools/t26/legacy.sh。原有业务、Cargo 清单、锁文件和 Data Core 均未修改。

配置表的 Candidate 只保存变动 Key。tables.rs 的注册请求把业务类型绑定到 Data Core Reader。Writer 只存在于实例 State。reader.rs 的 with_entry 支持点查，with_all 只在本次的全量 Save 使用。shared.rs 的 upsert 和 remove 把旧值移出表，transaction.rs 的 Row.before 持有它。Undo Journal 只记录已执行的计划与行下标，失败按逆序消费 before。内部 Writer 版本可能含补偿操作，因此订阅和历史都从事务有效计划登记。

## 统一提交边界

commit、rollback 和初始化恢复都使用 transact 与 execute。写锁覆盖冲突、字段和跨表校验、准备、Apply 与 Undo、版本推进、历史登记和 Changed Keys 登记。回滚计划也在这把写锁内生成。订阅取批、Resync、历史查询、Save 序列化与跨表读都受读锁保护。锁内不做文件操作、await 或异步唤醒。读侧重入检查也覆盖 Save 互斥锁和 Startup 打开文件之前。

普通失败在第一次写入前返回或由 Undo 恢复。事务锁中毒、存储错误、Undo 失败和写作用域内的模型 panic 隔离实例。即使登记中途已更改内部状态，后续也无法读取版本、Running、历史或部分通知。Scope 在解锁后关闭并唤醒订阅者。异常处理不承诺任意 panic 都回滚，双重 panic、进程中止、OOM 及恶意回调超出保证。

## 增量及接口

相对 6825b00，五个生产源文件的文本差异共增加 625 行，删除 49 行，净增 576 行，包含同文件内的条件编译探针与注释。口径为 git diff --numstat 的 persistence.rs、tables.rs、tables/startup.rs、tables/transaction.rs 和 tables/transaction/history.rs。另有独立测试、脚本、示例及文档。

- ConfigTables 增加 history_limits、register_persistent、startup。Startup 只开放 table、add_validator。
- Running 增加 history 和 commit_info，返回 HistoryInfo 和可选 CommitInfo。HistoryLimits 配置容量。
- ConfigCenter 增加 rollback 和 save。不可达的目标返回 ConfigError::HistoryUnavailable。持久化沿用 StartupError<ConfigError>。
- 继续支持原来的 register、freeze、begin、commit、with_running、subscribe 和 resync。无新增第三方依赖、unsafe、平台 Task、线程、管理器或独立调度机制。

详细说明见[内存历史](RS-T26-history-report.md)、[回滚](RS-T26-rollback-report.md)、[持久化](RS-T26-persistence-report.md)和[使用指南](../user-guide/config-center.md)。
