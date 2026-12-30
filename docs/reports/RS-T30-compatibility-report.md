# RS-T30 兼容性审计

## R2 当前结论

生产修改限于 nos-forwarding 和 Platform linux/route.rs。原 replace_route、delete_route 及其他调用者的预查不变。测试中要求 Conflict 的旧 metric 18 夹具改到 4242，metric 18 共存另有逐批核验。没有更改命令或输出格式。应用状态和确认时间的语义见[正式裁决](RS-T30-R1-architecture-decisions.md)。

随机种子 304242。diff 内 1,000 个 EVENT 与 1,000 个 CHECK 保存每批意图、CLI 两表和独立 Linux 主表。覆盖默认、/10、/24、/32、双出口、批量增删改。每批比对完整行数、下一跳、设备、来源和 FIB 标识，并独立要求外部 77/18 行保持。ack 使用一次性网络命名空间，注入拒绝和丢失已成功 ACK 的响应，覆盖旧状态保持、失败期间目标替换和删除恢复。原始包 compare 覆盖网关失效和恢复。

## 以下为原阶段记录

R1 将同前缀不同 metric 从统一冲突修订为允许共存。测试 05 实测可共存，06 证实同 metric 排他新增不覆盖已存在的外部路径。07～10 表明仅凭协议号或已确认旧 FIB 不能安全修改或删除。详见[证据](RS-T30-R1-netlink-operation-report.md)。旧产品外部冲突断言不能直接作为新语义的通过证据。

与 7eee16ea89664bde3ec6beea6252bd94f951bf63 对照，生产代码、依赖、公共表、产品装配和 Runtime 均未修改。Release 探针只在临时副本中编译。正式产品测试沿用 256 键配置容量，1000 键超限不能作为正常增量样本。1M 仅用于内存实验。

原实现的三路由器两主机拓扑、四会话查询、静态增删改、链路切换和 Startup 见基线包。此处没有 RS-T30 新实现的行为兼容、订阅者重建、逐批差分或双架构结论。RS-T29 及合入 main 的 CI 只覆盖相应修订。
本地修改前 cargo fmt --all -- --check、cargo clippy --locked --workspace --all-targets -- -D warnings、cargo test --locked --workspace 退出码均为 0。原始输出在 baseline.tar.gz 的 workspace.log。
