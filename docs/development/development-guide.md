# Gemini-NOS-RS 业务开发指南

## 工程组织

使用 Rust stable、Edition 2024、Cargo Workspace resolver 3。首次使用安装 rustup，保证 Bash、Git 和系统链接器可用。工具链文件选择 stable，具体版本随验证记录保存。复现历史结果可用日志中的版本安装相同组件并设置 RUSTUP_TOOLCHAIN。

- 新 crate 必须有明确职责与使用者，加入根 members，继承 workspace.package 和 workspace.lints。先按内聚职责组织 module，需要独立依赖边界或独立复用时再拆 crate。禁止循环依赖和无实现占位。
- 当前各成员在自己的 Cargo.toml 声明直接依赖，版本解析共用根 Cargo.lock。引入时说明需求、标准库替代方案、维护与许可、特性及平台影响。用 `cargo tree -e features` 检视传递依赖。提交 Cargo.lock，单独说明升级原因，验证使用锁定版本。
- Model 只描述公共语义，Platform 不引用网络模型。Product 显式传入依赖，业务不通过全局变量发现服务。

## Rust 与 API

按 rustfmt 格式化，类型用 UpperCamelCase，函数和模块用 snake_case，常量用 SCREAMING_SNAKE_CASE。默认私有，必要时先用 pub(crate)。不同语义的 ID 用独立类型，有限状态用 enum。公开接口记录所有权、失败条件、阻塞行为及可运行示例。

当前 workspace 禁止 unsafe。未来如 FFI 确有必要，先评审安全替代和边界调整，隔离到最小适配单元，逐处说明 SAFETY 不变量、别名、生命周期和线程条件，提供安全封装与针对性测试。不得为绕过检查放宽全局规则。

可恢复失败返回带上下文的 Result，区分无数据、冲突、权限不足和后端故障。用 ? 传播，由调用边界决定重试、降级或告警。生产路径避免 unwrap 和 expect，拒绝静默丢弃错误。日志不得泄露凭据。

## 并发与数据访问

1. 优先借用和单一所有者。跨任务共享时说明 Send、Sync 要求及释放条件。Arc 只管理共享生命周期，内部可变性另行同步。
2. 锁定范围尽量小，记录多锁顺序，释放同步锁后再 await 或调用外部回调。使用原子操作时解释内存顺序。避免无界队列，明确满载、关闭、取消和超时行为。
3. Tokio 任务要有退出和回收路径。阻塞工作与运行时工作线程隔离。为关键任务指定观察者，不丢弃退出结果。
4. 公共状态写入限于授权所有者，读者不得绕过句柄修改后端。订阅者遇 ResyncRequired 时重建，版本跳跃本身可能来自合并。配置提交结果与业务应用结果分别记录。私有协议状态由业务直接管理。

## 验证与交付

在任意目录调用仓库内的 `scripts/verify.sh`。本地与 GitHub Actions 使用同一脚本，按顺序验证格式、全目标检查、Clippy 零警告、工作区测试、文档测试、Release 构建和 API 文档。首个失败返回非零状态。检查 `target/verification/*.log` 中的提交、工作区、环境和命令结果。该目录会被 cargo clean 清理，交付时归档所引用的原始日志。CI 分别上传两个架构的日志。

- 单元测试覆盖本地不变量和失败路径，跨模块行为用集成测试，公开示例用文档测试。并发用可控同步点和超时验证，避免依赖固定睡眠。性能报告说明硬件、数据规模、读写比例、样本分布和基线。
- 从远端实际提交开始，保留他人改动。提交以任务编号开头，按可审查变更拆分。检查 `git diff --cached --check`，禁止提交构建产物、密钥和无关文件。
- 脚本负责生成结果，AI 负责分析证据和检查架构边界。交付报告区分本地结果、远端提交及 CI 实际状态。未完成的 CI 标注未验证。推送后核对远端 SHA 和工作区，任何必选项未通过则为 NOT READY。按任务审核节点停止。

## M3 业务开发指南 · 以未来 OSPF 邻接观察为例

这是接入检查表，不提供协议实现或假定已有多协议输入。先参照[真实 Route 路径](../architecture/data/RS-T22-data-core.md)和[装配源码](../../products/router/src/product.rs)。

1. 为独立协议划定业务 Crate，明确输入、输出、状态失败语义、停止所有者和测试调用方，再加入 workspace.members。
2. 公共语义置于对应 Model Crate，依赖 Contract。邻居计时器、重传与私有状态机留业务内部，禁止 Model 引用 Manager。
3. 区分配置与观察结果，明确键的实例范围、相等和排序，TableSpec 关联 Key、Entry 和稳定 NAME。先验证非法地址、重复键和删除。
4. 在业务 prepare 创建私有 Table，调用 share_table，唯一 writer 随 Manager 移动。仅在需要公开能力时参考 create_rib 建局部目录。
5. 邻接精确访问可评估 HashMap，需要稳定范围再评估 BTreeMap，前缀匹配才考虑 Patricia。记录锁内克隆上限。
6. Product 从 Interface Query 取得 reader 和状态订阅，成对构造输入，避免混用实例。不要让业务自行查找全局对象。
7. 给每个消费者独立有界订阅，先 resync 并记录表版本，再 select 等待变化、输入失效和停止。
8. Changes 按键重读，缺行撤销，合并同键，释放读锁后执行 I/O。失步重新同步并包含旧键，Closed 使派生状态失效。配置版本单独记录。
9. 业务 Query 对外返回类型化结果与有效性，限定分页，说明弱一致性。邻接变化如何输入 Route 需另审。
10. 参考[命令示例](../architecture/config/config-center.md)，业务提供 COMMANDS 和 Handler，Management 在 registry、Action、Queries 和 execute 中按同一特性接线。
11. 注册持久配置、容量和跨表规则，复用 Candidate 与配置表订阅。验证缺表、跨域冲突、历史预算、旧 Startup 和转换策略。
12. Product 显式 prepare、注入输入、持有监督句柄，按依赖启动，按反向顺序停止。启动失败要回收部分初始化结果。
13. 业务 cli 特性只接命令定义，管理域用可选依赖并开启 server。检查未选组合的 cargo tree、命令和启动文件，新增产品组合需独立评审。
14. 单测包含全量参考与增量差分、重复乱序、接口重建、溢出、订阅取消、写者退出、Query、参数、错误和资源预算。协议计时另需确定性测试。
15. 用隔离 netns 测启动、冷恢复、信号退出和关键任务失败，核对 join、FD、UDS、内核条目和未选域。运行 scripts/verify.sh、受影响组合和原生双架构 CI。涉及网关必须回归 T31 V32。

### 完整 Product 示例

直接使用 [T34 装配设计中的 B 完整 Rust 源码](../reports/RS-T34-assembly-design.md) 与当前 [product.rs](../../products/router/src/product.rs)，参数、Runtime 和进程退出分别见 [args.rs](../../products/router/src/args.rs)、[main.rs](../../products/router/src/main.rs)。下列命令从固定版本提取完整可编译实例，保留相对路径和依赖，无需在工作树创建示例包。

```bash
example=$(mktemp -d)
git archive 4144e1c Cargo.toml Cargo.lock rust-toolchain.toml crates products tools | tar -xC "$example"
(cd "$example" && cargo build --locked --release -p nos-router)
```
