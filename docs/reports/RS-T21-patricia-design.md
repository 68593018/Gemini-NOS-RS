# RS-T21 · Patricia Trie 设计

[实现](../../crates/platform/src/data/patricia.rs) 由 Platform Data Core 导出。业务所有者在 Tables 初始化时选择后端，Product 不选择，默认仍为 HashMap。Route、Forwarding 和业务 Model 未变。

```text
Tables.create_ordered_prefix::<S,_>(PatriciaTrie::default())
 ├─ WriteHandle（唯一）
 └─ Prepared → Reader / OrderedReader / PrefixReader
                 ↓ 同一个 ReadHandle
             Shared → RwLock<Versioned<Table>> + Subscribers
                                  ↓
                        PatriciaTrie { root, len }
                                  ↓
          Box<Node { key, depth, value: Option<V>, child }>
                           0 ↙                  ↘ 1
                     Option<Box<Node>>    Option<Box<Node>>
```

节点独占子树，空树无哨兵。depth 指有效位数，纯分支借助一个克隆的代表键保存路径，只有前 depth 位参与比较。原键删除后这些位仍有效。分支变成实际前缀时换成调用者的规范键。纯分支必有两个孩子。实际节点允许零至两个孩子，/0 可直接占根。无父指针、环、额外索引、锁或通知。Entry 随节点移动，查询返回借用。

## 插入与删除

```text
插入 1011/4     再插入 100/3       再插入 10/2       删除 10/2 和 100/3
1011●               10○               10●                 1011●
                   /   \             /   \
                100●  1011●       100●  1011●
```

● 保存 Entry，○ 仅分支。沿边比较直到较短长度或首个差异。新键更短且覆盖旧节点时，新键成为父节点。中途分叉时创建公共分支并挂回原 Box。相同深度和位串仅替换值。删除先移走精确节点的值，回溯时移除空叶或以唯一孩子顶替空父。删除不存在键直接返回。len 只计算有值节点。

## 键与复杂度

K 实现 PrefixKey + Clone。32 位和 128 位分别由不同类型及实例承载。公共表沿用 Eq、Hash、Send、Sync 等要求。测试 Net<W> 将地址高位对齐，按地址再按长度派生 Eq/Hash/Ord。实际业务键接入前也须以规范地址和长度验证上述语义。PrefixKey 的 MAX_BITS、prefix_len、bit_at 足以分段计算公共长度和覆盖关系，无需构造中间键。构造器拒绝过长输入并清零主机位。insert 在修改前断言 is_canonical，既有返回值只表示旧 Entry。调用者必须在写锁外校验外部输入，违反契约的 panic 会使共享锁中毒。

位访问为常数时，比较从上一分支位之后继续，任一路径至多 W+1 个节点，定位总位工作 O(W)。写入另有规范检查和分支克隆。递归写操作栈 O(W)，只读路径迭代。键克隆与 Ord 的成本依赖具体实现。支持常用地址位宽，未验证极大自定义位宽的栈安全。

| 能力 | HashMap | BTreeMap | PatriciaTrie |
|---|---|---|---|
| Storage / Reader / WriteHandle / Subscription | 有 | 有 | 有 |
| OrderedStorage / OrderedReader | 无 | 有 | 有，要求相容 Ord |
| PrefixStorage / PrefixReader | 无 | 无 | 有 |
| 严格子树分页 | 无 | 仅相容区间 | 相容区间 |

目录只暴露注册时声明的能力。require、require_ordered、require_prefix 均在 prepare 前声明。prepare 消费目录，取到的视图可在 Prepared 释放后继续使用。
