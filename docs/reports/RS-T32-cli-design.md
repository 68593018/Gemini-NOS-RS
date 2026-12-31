# RS-T32 声明式 CLI 设计

## 注册与执行

[Registry](../../crates/syscomp/cli/src/lib.rs) 是普通 Rust 库。Command<H> 持有 Mode、固定词切片、Param 切片、末项可选标志、帮助、业务 Handler 枚举。H 保留业务类型，注册时用 Management 的 Action 枚举包裹。这样业务 Crate 无需依赖 Management，Product 无需维护命令清单。依赖检查保持单向。原 T27 锁文件逐字比较改为剔除新增本地库及四条引用和客户端已锁定的 nix 依赖边后比较完整 TOML，第三方版本和校验和仍受约束。

Management::new 按 feature 只注册已选命令，一次性建立按词数排列的索引。重叠模式下固定头相同就拒绝整批。匹配只接受完整单词，不推断缩写。长固定头优先，因而 show interface status 命中 Status，rollback to 缺版本时提示版本。两者均不依赖注册顺序。注册约束是固定词后最多两个参数且只有末项可选，符合当前清单。

Session 从 Candidate 和选中接口推导模式。输入先过滤控制符再分词，resolve 查找声明，validate 返回 Handler 和已校验的 Value 切片所需数据。地址为 Ipv4Addr，整数为有界 u64，接口名复用模型检查，Choice 仅返回列举的静态值，Prefix、Cidr 保留地址和长度的区别。业务做模型构造及依赖当前状态的校验。框架不碰业务表。事务仍须 commit。磁盘操作沿用原来串行许可。

help、?、行尾空格加 ?、Tab 都读取同一份定义。补全先检查前置词和已完成参数，再给出关键字、枚举、参数占位符或可回车标记。TTY 使用已锁定 nix 的 termios 功能，单个关键字直接补齐，其余列出候选。通过原连接发送末尾 Tab，不增加报文类型。非交互执行仍按行处理。

## 增加一条命令

已有业务内加一个 Handler 分支和 Command 条目，在 execute 中解构 Value，调用现有 Query 或 Candidate，并补上模式、帮助及错误测试。无须修改 Product 或再写补全表。新业务仍需显式引入 feature、注册和相应的上下文绑定。

下列是可独立阅读的单命令版本，使用与生产相同的类型和返回值。生产文件把同域分支共用的上下文检查与格式化合并，见 [Interface](../../crates/network/interface/src/cli.rs) 和 [Route](../../crates/router/route/src/cli.rs)。

### Interface 配置

```rust
use nos_cli_spec::{Command, Mode, Output, Param, Value};
use nos_model_interface::InterfaceConfigTable;
use nos_platform::config::tables::{Candidate, ConfigError, ConfigTable};

#[derive(Clone, Copy)]
enum Handler { Mtu }

const MTU: Command<Handler> = Command::new(
    Mode::Interface, &["mtu"], &[Param::Integer("MTU", 68, 65535)],
    "IPv4 MTU in bytes", Handler::Mtu,
);

impl Handler {
    fn execute(self, tx: &mut Candidate, table: &ConfigTable<InterfaceConfigTable>,
               name: &str, args: &[Value<'_>]) -> Output {
        let (Self::Mtu, [Value::Integer(mtu)]) = (self, args) else {
            return Err("invalid interface command".into());
        };
        tx.update(table, name.to_owned(), |old| {
            let mut settings = old.ok_or(ConfigError::Invalid("unknown interface"))?;
            settings.mtu = Some(*mtu as u32);
            Ok(Some(settings))
        }).map_err(|e| format!("{e:?}"))?;
        Ok("candidate updated".into())
    }
}
```

### Route 查询

```rust
use nos_cli_spec::{Command, Mode, Output, Param, Value, timed};
use nos_model_route::Prefix;
use nos_route::{Query, cli::{path, status}};

#[derive(Clone, Copy)]
enum Handler { Show }

const ROUTES: Command<Handler> = Command::new(
    Mode::Any, &["show", "ip", "route"], &[Param::Prefix],
    "Selected IPv4 routes", Handler::Show,
).optional();

impl Handler {
    fn execute(self, q: &Query, args: &[Value<'_>], ns: &mut u64) -> Output {
        let mut out = vec![status(q, ns)?];
        let rows = match (self, args) {
            (Self::Show, []) => timed(ns, || q.all()),
            (Self::Show, [Value::Prefix(ip, len)]) => {
                let p = Prefix::new(*ip, *len)?;
                timed(ns, || q.get(p)).map(|row| row.into_iter().collect())
            }
            _ => return Err("invalid route arguments".into()),
        }.map_err(|_| "RIB unavailable")?;
        if rows.is_empty() && !args.is_empty() { out.push("not found".into()) }
        out.extend(rows.iter().map(path));
        Ok(out.join("\n"))
    }
}
```
