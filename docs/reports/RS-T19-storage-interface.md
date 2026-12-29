# RS-T19 · Storage 能力与扩展指南

|后端|Storage|OrderedStorage|PrefixStorage|状态|
|---|---|---|---|---|
|HashMap|是|否|否|既有默认实现|
|BTreeMap|是|是|否|RS-T20 规划|
|Patricia Trie|是|是|是|RS-T21 规划|
|HashMap ＋有序索引|是|是|否|仅目标组合|

基础接口延续 get、insert、remove、iter、len、is_empty。两个扩展 Trait 分别只继承 Storage。版本、锁、变更合并和通知均在后端之外。业务决定对实例公开哪些能力。普通 HashMap 表没有附加字段或按能力分支的查询路径。

## 如何接入新后端

1. 在业务无关的后端实现 Storage。Key 和 Entry 对齐 TableSpec。保持插入、替换和删除的旧值语义，迭代返回借用。公共表 Key 还需 Clone、Eq、Hash、Send、Sync，以支持 M1 变化集合。保持共享引用可安全并发读取。
2. RS-T20 实现 OrderedStorage 的 range，接收两个 Bound 引用。利用索引直接定位下界，按唯一 Key 升序输出，支持 Included、Excluded、Unbounded。默认 seek 取大于等于的首项，next 取严格后继。使用 create_ordered 注册。复用 [capabilities.rs](../../crates/platform/tests/capabilities.rs) 中的空区间、删游标、断档和边界用例。
3. RS-T21 在 Model 实现 nos_contract::PrefixKey。每个地址族使用独立类型，MAX_BITS 分别为 32 或 128。bit_at 从最高位 0 开始，范围外返回 None。构造时拒绝超长，清零或拒绝非零主机位，等价、哈希及排序应区分长度。is_canonical 用于校验，未在每次读写时扫描。/0 覆盖全族，满长键无严格子网。
4. PrefixStorage 以 get 做精确匹配，longest_match 包含自身，ancestors 从最近严格祖先开始，parent 取其中首项，descendants 仅返回严格子前缀，顺序由后端决定。无匹配返回 None 或空迭代器。用前缀索引定位，禁止回退到 iter 全扫。只提供前缀时使用 create_prefix。若同时实现有序能力，使用 create_ordered_prefix，两个视图共享同一张表。
5. 用同一个测试表分别跑泛型和公共读写、分页、订阅、回绕与并发回归。验证定位复杂度并测量索引开销。具体后端通过 ReadHandle 的泛型实现自动满足内部读取接口，无需改动公共 Reader、订阅内核、Product 或 TableSpec。

当前验证后端仅在集成测试内编译。能力契约通过不代表规划中的生产索引已实现或达到性能指标。
