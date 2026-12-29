# RS-T10 Interface 设计

## 从配置到观测

`nos_model::interface` 定义以下公共类型。持久化配置只使用名称，允许合法的目标接口尚不存在。

|类型|语义|
|---|---|
|Interfaces|BTreeMap<String, Settings> 的新类型。名称按 UTF-8 字节计 1～15，排除点与双点、空白、控制字符、斜线及冒号|
|Settings|admin 为可选 Admin::Up 或 Down，mtu 为可选 u32，IPv4 addresses 为 Vec<Address>。未配置属性保留当前内核值|
|Address|Ipv4Addr 和 u8 长度。Validate 要求长度 0～32，拒绝 0/8、组播、保留高段和同一接口的重复 IP，即使长度不同。MTU 的配置范围为 68～65535，具体设备限制由内核判断|
|State|name、index、admin、oper、mtu、mac 与有序去重的实际 IPv4 地址集合。Oper 可表示 Unknown、NotPresent、Down、LowerLayerDown、Testing、Dormant、Up 和 Other(u8)|
|InterfaceTable|Contract::TableSpec，键为 String，值为 State。每个存在的接口一行，包括未配置的接口|

Config<Interfaces> 沿用 begin、edit、commit、rollback、save、load。取消通过丢弃 Candidate。serde 只持久化配置。验证为纯数据检查。最新版本订阅合并中间提交。业务串行处理已获取的版本，完成后取最新未读版本。回滚会产生新版本，Startup 的保存版本由 Config Center 恢复。

## 运行模型与 API

Linux 开启 nos-network/interface 时依赖 nos-model/interface、nos-platform/linux-access 和 Tokio。Model 只使用 Contract 与 serde。锁文件新增 tokio-macros 2.7.2，为 Tokio select! 等待多个可取消事件所需，原版本均保留。默认 Platform 生产编译图仍为 8 个外部包。Network 不直接引用第三方 Netlink 类型。

- `Manager::new(config, writer, reader, open)` 注入 Config Subscription、同一张表的写读句柄和返回 (Linux, Events) 的连接函数。构造时读取既有行供首次差异校正。调用者必须保证两个句柄配对。
- `Manager::run(stop)` 由调用者在目标网络空间启动。一个 Task、两个 socket、零新增线程。不建立独立运行时。先打开请求连接和组播订阅，再查询。初始化失败返回 Error::Linux 或 Table，无有效 Ready。配置源关闭返回 ConfigClosed。
- `Query::all()`、`Query::get(name)` 通过 ReadHandle 复制结构化 State。锁只跨同步访问，禁止在回调中重入。查询不经过 Manager 消息队列。
- `Query::report()` 读取最新 Report，含 sync、version、按接口名的 applications、writes、updates、recoveries。writes 是 Linux Access 写方法调用次数，含被拒绝的尝试。updates 计发生变化的行操作。Report 与表分别读取，未提供跨对象事务快照。
- stop 发送或发送端关闭时中断业务 Future。Drop 标记 Stopped、撤回表行并释放写句柄、订阅和 socket。调用方应等待 JoinHandle。保留 Linux 接口状态和地址。中途取消后由新实例先读取内核。

## 协调、漂移与所有权

收到版本后标记 Pending。按真实快照计算需删的自有地址、管理状态、MTU 和需加的地址。所有写操作走 Linux Access，之后重新 Dump。只在确认配置属性满足、所需地址均存在且无未完成删除时标记 Applied。缺少接口、属性偏离或地址删除被保护时标记 Failed 并提供原因。部分成功仍发布实际结果。不会回滚 Running，也不会在每次外部事件后重写配置。新提交（含重复提交）、回滚和重启会再次协调。观察到实际状态已满足时也可恢复 Applied。调用者应将 Report 版本与目标版本比较，Manager 尚未消费的新版本应视作等待中。

只在本次实例成功独占新增地址后记录 (名称、索引、地址与长度)。预先存在的地址即使符合配置也不接管。撤销配置只删除有记录的精确目标，先删不再需要的次地址。仍有同网段次地址时沿用 Platform 主地址保护，保留原地址并报告失败。删除接口、改名、删除地址或观察到对象消失会撤销相应依据。重启及 Startup 恢复不重建所有权，保留已存在的地址。丢失事件时原记录仅用于提示未确认的清理，不再授权删除。没有资源数据库。外部程序在检查与写入之间替换同名、同索引、同地址对象仍存在内核级竞争窗口，需协调写入者。

## 同步有效性与公共订阅

启动和运行期均在事件订阅有效时依次 Dump Links、IPv4 地址。事件仅提示变化和撤销所有权，不能覆盖查询值。按索引临时关联地址，按名称发布。若存在无对应接口的地址或查询期间可读的接口、地址事件，重新查询。每次最多排空 512 条、最多 8 轮，持续竞争会返回 Resync。初次发现失败直接退出。正常运行中出现接收异常、超时、残缺响应等，先标记 Lost、撤回旧行、释放旧连接，每隔 100 ms 尝试重新订阅和全量查询。重新确认前不重放不确定的写操作。异常恢复后仍有偏差需重新提交。

正常同步比较新旧 State，仅将变化项通过 apply_batch 的 Upsert、Remove 提交。独立订阅者按 Change Set 重读当前键，收到 ResyncRequired 后调用 resync。数据表的慢订阅者溢出与 Linux socket 丢事件属于不同层次。后续业务需结合 Query::report().sync 使用 ReadHandle，仅 Ready 时消费，并在 Lost 或 Stopped 时放弃缓存。Starting、Lost、Stopped 期间空表不能解释为已确认无接口。

快照与事件无内核原子边界，外部变化停止后重新核实并收敛。每次相关事件可能导致全量扫描，数据量和事件频率会影响成本。未提供无丢失保证、跨重启连续性或外部写入互斥。正式 Runtime 及产品组装留待 RS-T14。
