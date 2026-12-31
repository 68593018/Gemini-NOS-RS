# RS-T33 实时弱一致分页

[Route](../../crates/router/route/src/lib.rs) 和 [Forwarding](../../crates/router/forwarding/src/lib.rs) 分别在既有 RibReader 和 FibReader 增加 page。唯一写者不变。参数为可选 IPv4 Prefix 和 1 至 1024 的条数，越界在分配及读表前拒绝。Prefix 同时保存网络地址和长度，默认路由与同址不同长度可独立定位。

首次无下界，后续采用 Excluded(last)。[有序读取](../../crates/platform/src/data/reader.rs) 进入 [Patricia 遍历](../../crates/platform/src/data/patricia.rs) 时沿键路径下探，只保留待访右子树，定位成本受键位宽限制。删除上页末键不会影响下界。无 offset、二次索引、持久游标或跨页快照。

业务在锁外预分配，在一次读锁内最多访问 size+1 条，只克隆前 size 条。额外行用于判断 More，不作为续读位置。Some(last) 是本页实际返回的最后一键，None 表示本页观察不到后继。多探测的行下次重新读取。返回时锁已释放。单次持锁还受接口名复制、内存分配及调度影响。

并发更新时，已越过位置的新键可跳过，后方新键可出现。读取前已删除的行不再返回，已复制的行仍可能显示。每页反映各自的当前内容。下一页可能变为空表，此时正常结束。首帧版本只描述当时的报告。业务进入不可用状态会结束续读。需要原子视图的调用方不能把多页结果解释为同一版本。

## 完整 RIB 分页调用

以下函数接受已有 Route Query，把每批所有权交给调用者，回调返回错误即停止。生产实现和边界回归见 [pages33](../../products/router/tests/pages33.rs)。

```rust
use nos_model_route::Entry;
use nos_route::Query;

pub fn visit_rib(
    query: &Query,
    mut consume: impl FnMut(Vec<Entry>) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let mut after = None;
    loop {
        let (entries, next) = query.reader().page(after, 256)?;
        consume(entries)?;
        let Some(last) = next else { return Ok(()) };
        after = Some(last);
    }
}
```
