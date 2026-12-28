# RS-T1 强类型表设计

## 类型与职责

业务定义标记类型 S 并实现 `nos_platform::data::TableSpec`。关联类型 Key 与 Entry 确定数据形状，NAME 仅为诊断标签，不参与寻址或注册。不同规格的表即使字段类型相同也不能互相赋值。若要求单独传递的键或值也能区分业务域，模型作者应定义不同的 newtype，Rust 类型别名不能提供这种隔离。

`Table<S, B>` 持有私有后端 B 和零大小的 `PhantomData<fn() -> S>`，只关联规格身份，无需创建或持有 S。定义处的 `B: Storage<Key = S::Key, Entry = S::Entry>` 保证两个关联类型同时匹配。方法经泛型静态分发。Platform 不导入任何网络模型，接口和路由示例只存在于集成测试。

默认 B 是 `HashMap<S::Key, S::Entry>`。直接为标准库 HashMap 实现 Storage，只有该实现要求键满足 Eq + Hash。Entry 无 Clone、Default、Debug 或序列化约束。WriteError 的派生能力按使用需要有条件提供。

## Storage 契约

每个实现绑定一组 Key、Entry。后端拥有唯一键集合，键的等价关系在存储期间应稳定。get 返回不可变借用，contains 默认用 get 判断。insert 接收所有有效键值对，新增返回 None，替换返回旧值。remove 返回被移出的值，缺失返回 None。len 统计键数，is_empty 默认检查长度。iter 用静态迭代器每对返回一次 (&Key, &Entry)，无顺序保证。所有引用受后端借用期约束。

要更换后端，实现上述契约后通过 `Table::<Spec, _>::with_storage(backend)` 移入。测试中的 Linear 只需 PartialEq，支持预装数据且没有 Default。生产只实现 HashMap。最长前缀匹配等扩展查询不属于本契约。不支持需要拒绝有效写入的容量受限后端，若有此需求须先重新设计错误传递。

## 表操作与数据生命周期

下表中 K 和 V 分别代表 S::Key 和 S::Entry。写入需独占借用表，查询只需共享借用。

| 方法 | 结果与所有权 |
|---|---|
| new() / default() | 要求 B: Default，采用其默认内容，标准 HashMap 初始为空 |
| with_storage(B) | 接收现有存储，保留原内容，无 Default 要求 |
| get(&K) / contains(&K) | Option<&V> / bool，缺失为 None / false |
| insert(K, V) | Result<(), WriteError<V>>，重复返回 AlreadyExists(V)，原值保留 |
| update(K, V) | 同上，缺失返回 Missing(V)，成功时释放被替换的旧值 |
| upsert(K, V) | Option<V>，新增返回 None，替换移交旧值 |
| remove(&K) | Option<V>，移交被删值，重复删除返回 None |
| len() / is_empty() | usize / bool |
| iter() | impl Iterator，元素为 (&K, &V)，不暴露可变对象 |

条件写先检查成员资格，通过后才调用后端 insert。拒绝时输入键按所有权规则释放，输入值随错误交还。独占借用与后端成员稳定约定保证两步间没有其他表写入。成功路径可能查询两次，T1 不为特定后端增加优化接口。此保证只覆盖约定的操作错误，不提供 panic 回滚。

读取链路为 Table::get → Storage::get → HashMap::get，全程传递引用。测试比较移入前后 String 缓冲地址、重复读取和迭代所得表项地址，并用编译反例验证仍在使用的借用会阻止删除。表释放时仅释放仍持有的内容。公共接口不提供 get_mut、可变迭代或后端访问器。不可变引用不会消除模型自身的内部可变性，模型需避免用内部可变性绕过写入路径。

## 验证及后续边界

运行 `./scripts/verify.sh` 覆盖集成测试、编译反例和工程回归。10 万条逐条操作只检查正确性，未测量性能、内存峰值或并发行为。

- RS-T2 建议确定表所有者、读写能力和共享生命周期，评估借用如何受访问范围约束。
- RS-T3 再设计变更集合、通知及失步处理。当前操作不保留历史。
- RS-T4 再验证并发、批处理与可见性。当前没有锁、后台任务或事务语义。
