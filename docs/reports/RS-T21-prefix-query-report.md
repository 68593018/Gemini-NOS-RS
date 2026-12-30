# RS-T21 · 前缀查询

[算法](../../crates/platform/src/data/patricia.rs) 的 covering 迭代器从根沿查询位下降。遇压缩边不匹配或超出查询长度就停止。精确查询还要求相同长度。LPM 取最后一个有值节点。Parent 在相同长度前停止，Ancestors 将路径上的严格祖先引用逆序输出。Parent 无需分配祖先列表。

```text
10.1.2.4/32 → 10/8 → 10.1/16 → 10.1.2/24 → 与 .3/32 分歧
                                                ↓
                                        返回最后一次命中 /24
```

严格 descendants 在定位期间不保留兄弟子树。查询止于边中间就从下方节点开始，止于已有节点就只压入孩子。惰性 DFS 仅保存尚未访问的路径分支。原 PrefixReader::descendants 仍会在一次读锁中走完整个子树。

## 通用有界访问

对地址优先、同地址短前缀优先的键，严格后代恰是 (root, last_host]。last_host 保留 root 网络位，将主机位全置一并使用最大长度。/0 不需要计算溢出的下一网络，主机根的区间为空。PrefixKey 无构造函数，由键所有者提供末主机键，[合成键示例](../../tools/t21/key.rs) 与 [分页测试](../../tools/t21/check.rs) 展示实际调用。

```rust
let hi = root.last();
let page = ordered.page(
    (Excluded(&root), Included(&hi)), cursor.as_ref(), limit,
    |key, value| rows.push(project(key, value)),
)?;
cursor = page.last_key;
```

每次调用只锁一次，先用较大的下界定位，再取至多 limit 个回调。仅投影必要字段，返回后格式化。count 是实际行数。空页或短页结束，满页可再查一次。游标不必存在。测试在页间删除游标、在两侧插入并补入根，后续页仅返回游标之后且仍在区间中的键，末主机被包含。页间允许变化，无长生命周期锁或快照。需要分页的所有者应同时注册 Ordered 能力。
