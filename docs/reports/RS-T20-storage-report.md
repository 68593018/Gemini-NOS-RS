# RS-T20 · BTreeMap 实现与架构边界

## 接入方式

生产变更只在 [storage.rs](../../crates/platform/src/data/storage.rs)。第 1 行扩展标准库导入，原文件末尾追加 37 行（含空行）。Git 计入替换的导入行为 +38/−1。未修改现有 Trait、HashMap 实现、目录、公共读取、写入、版本、订阅、同步机制或业务。shared.rs 仅在 cfg(test) 的 public_wrap 模块把原测试提取为泛型函数，保留原用例，增加 BTreeMap 调用。详见[源码审计](evidence/RS-T20/audit.log)。

|职责|实现|
|---|---|
|Storage|直接转交标准库 get、insert、remove、len 和 iter。contains、is_empty 继承默认实现|
|OrderedStorage|原生 BTreeMap::range 返回借用迭代器。Seek、Next 沿用 Trait 默认实现|
|PrefixStorage|未实现。PrefixKey 即使本身可排序，也不能给 BTreeMap 增加前缀能力|
|选择与注册|所有者调用 create_ordered，消费者声明 require 或 require_ordered。默认 create 继续返回 HashMap 写端|
|一致性|同一表的 Basic 与 Ordered 视图共享唯一 Writer、RwLock、版本及 M1 订阅槽管理|

基础后端只要求 K 实现 Ord，Entry 无 Clone 约束。公共注册沿用 M1 变化集合对键的 Hash、Eq、Clone 等要求。键的排序、相等与哈希语义应一致，注册期间只公开声明的能力。插入同键时 Storage 返回旧值。Table::insert 仍拒绝重复，Table::upsert 可替换。删除缺失键返回 None。

```rust
let mut tables = Tables::new();
let request = tables.require_ordered::<Rows>();
let writer = tables.create_ordered::<Rows, _>(BTreeMap::new()).unwrap();
let prepared = tables.prepare().unwrap();
let reader = prepared.reader(&request).unwrap();
drop(prepared);
```

## 定位与分页

```text
OrderedReader::page
  → 与 (last_key, +∞) 取交集
  → OrderedReader::range
  → ReadHandle 的 Ordered 实现取得一次读锁
  → OrderedStorage::range
  → BTreeMap::range 定位边界并按序借用
  → take(page_size) 限制后台迭代次数
```

直接调用 Trait 时也须安全。反向有界区间和上下界均排除同一键时返回空 Range，避免标准库拒绝区间。相等闭区间可以命中一项。其余合法边界原样传入。默认 seek 使用 Included，next 使用 Excluded，均只取首项。页间无锁或快照，已删除的游标只作为排序界限。插入游标之前的记录不会回补，之后的更新、插入和删除可见。

按单位键比较和访问成本计，定位为 O(log n)，读取 k 项为 O(log n + k)，后续还要计入回调和游标键克隆。没有辅助索引、全表扫描后跳过、排序或整表复制。实际路径同时由以下证据验证。

- [集成测试](../../crates/platform/tests/btree.rs)对空表和非空表分别检查 225 组边界，对照独立区间谓词。包含缺失键、游标删除、满页和实时修改。
- [百万项测试](evidence/RS-T20/targeted.log)使用不可 Clone 值和计数键。64 项页从 1、500000、999936 开始，实际比较 6、22、22 次。比较次数只衡量定位时键的比较，无法单独排除无比较的线性跳过。故同时核对上述源码路径与[分位置耗时](RS-T20-performance-report.md)。
- [编译检查](evidence/RS-T20/compile.log)包含构造有序写端的正例和克隆写端的反例。Prepare 对 HashMap 的 Ordered 需求及 BTreeMap 的 Prefix 需求均报告 Unsupported。

## 差分及并发

使用同一操作序列向独立实例的同规格表写入，逐批比较返回值、版本、无序变化集合、重同步后的完整数据和版本。2,000 轮包含同键更新、拒绝重复插入、删除及 200 次溢出，结束版本为 6,970，均为 35 行。另在同一目录中同时运行两种表，验证视图一致性、实例隔离、独立容量、取消等待、注销和 Writer 退出。版本回绕复用原测试注入，覆盖单次写和批中回绕，见[Release 回归](evidence/RS-T20/btree-release.log)。

未新增第三方依赖、unsafe、公共 API 或架构裁决。未迁移 Interface、RIB 或 FIB，未改变配置、管理及产品装配。
