# RS-T23 强类型配置表与增量 Candidate

## 基线与兼容性

[源码摘要与接口](evidence/RS-T23/base.txt) 对应 4887f818。旧 config/mod.rs 中
Config<C> 的 watch Sender 保存一个 Arc<Snapshot<C>>。snapshot 只增加引用，
begin 在锁外 Clone 整个 C，并保留旧基线。Transaction::edit 返回 &mut C。
commit 先核对实例并校验整个模型，再依据基线检查冲突并发布新快照。旧订阅、
persistence.rs 的 Startup、保存和回滚路径继续供现有业务使用。新模块没有 Product
装配点，没有第二份正式业务数据或同步逻辑。测试中的 Ports、Routes、Whole 都是合成模型。

## 注册、能力与所有权

模型所属组件提供独立 TableSpec、稳定 NAME、纯校验函数和独占 Storage。
注册按值接收后端，一次遍历核验初始数据。业务方必须保证 Key 的 Eq/Hash 与后端相符，
Entry 的相等关系稳定、Clone 有值语义，不能经内部可变性或外部别名改写共享值。
沿用 Data Core 的受信任组件边界。类型本身标识业务模型，目录以 NAME 判重，TypeId 区分规格。
不新增模型 Trait。HashMap 和 BTreeMap 都以 Basic 能力注册，后端选择留在声明方。
前缀存储满足相同约束时可走精确查询，本次不承诺 LPM 或分页。

ConfigTables 使用私有 Tables 创建唯一 WriteHandle，按规格保存到独占的 writers 集合；
Registration 包含目录请求和校验函数。freeze 消耗构建器，prepare 固化依赖。
ConfigCenter::table 经 Prepared::reader 校验请求实例，返回可缓存的 ConfigTable。
绑定后所有读取只经过私有 Reader。ConfigCenter 的 Arc 身份同时写入表能力和 Candidate，
跨实例编辑与读取在访问数据前失败。持有能力可延长表的只读生命周期。
ConfigTable 不向外提供 Reader、写句柄、订阅或绕过中心的存储访问。
Running 借用回调在 Data Core 的单表读锁内执行，必须短时、同步、无重入。
用户校验先于读锁，读回调不能让引用逸出。编辑期间没有跨调用的锁。

## 公共接口

nos_platform::config::tables 的新增内容如下。原模块和 Data Core 的接口不变。

|类型|入口及行为|
|---|---|
|ConfigTables|Default、register<S,B>(storage, check)、freeze(self)|
|Registration<S>|不可伪造的注册凭据，内部字段私有|
|ConfigCenter|table(&registration) 绑定、begin() 创建空增量|
|ConfigTable<S>|with_entry(&key, visitor) 借用 Running|
|Candidate|edit(&table,key,Option<Entry>)、with_entry(&table,&key,visitor)、len、is_empty、cancel(self)|
|ConfigError|Directory、Invalid、ForeignInstance、Poisoned。冻结和绑定沿用 DirectoryError|

check(&key, None) 校验查询和删除的 Key，Some 还需校验 Entry。模型用构造器确保规范性；
编辑定义为幂等 upsert/remove。单表唯一性等依赖视图的一致性约束及跨表引用留给
RS-T24 在提交边界复验。运行期可达性和下发结果不参与模型合法性。

## 增量、锁与生命周期

每个 Candidate 独占 TypeId 到类型擦除增量表的 HashMap。每表仅有一个
HashMap<Key,Change<Entry>>。内部类型恢复只依据注册规格，键和值在外部始终强类型。
Begin 仅克隆实例标识、初始化空索引及计数。首次命中 Running 时克隆一份 Original，
Key 和 Desired 移入。后续仅替换 Desired，查不到本地键才再取 Running。

|初始值|操作|保留结果|
|---|---|---|
|空|设 A、再设 B|空 → B|
|空|设 A、再删除，或直接删除|无|
|A|设 B、再设 C|A → C|
|A|设 B、再设 A|无|
|A|删除|A → 空|
|A|删除再设 B|A → B|
|A|删除再设 A|无|

恢复原值时删除增量并减计数，容量过大时收缩，最后一项清空时移除该表。
下一次编辑重取当时的 Running。读取命中增量直接借用 Desired，包括删除标记；
否则查询当前 Running 一键。各 Candidate 之间没有共享编辑状态。取消消耗所有权，
自然 Drop 同样释放变更，无后台任务、通知、历史或版本变化。
Begin 为常数成本，首次编辑为索引加后端点查和单值复制，重复编辑均摊常数次哈希操作，
扩容或收缩可触及当前增量。释放取决于变更及其析构成本。外层桶可能保留曾触及的表容量。

## 后续事务与显示边界

RS-T24 需要让所有配置读取和事务共用实例级一致性边界，包括已缓存的 ConfigTable；
现有回调签名允许内部加入短期共享锁。跨表一致读取另需受限作用域，连续两次独立查询
不保证同一时点。提交应消费 Candidate，先核验实例，在统一排他边界中重读 Original
检查冲突，校验最终单表及跨表视图，并准备 Undo 和失败处置。需覆盖部分写入、异常、
恢复失败及不可用状态，成功后才能对外发布。连续多个 Data Core Batch 没有跨表回滚语义。
本次不提供提交入口。

以后显示有序表时需在注册时声明 Ordered 能力，按需整理 K 条增量为有序索引，
与 Running 范围迭代双路合并。同键以 Desired 为准，跳过删除，按可见条目数截页。
游标携带实例、表、最后处理键和版本/编辑代次，下次从开区间继续，变化后要求重启
或显式采用弱一致视图。Hash 后端需要另选有序索引才能保证按键分页。
