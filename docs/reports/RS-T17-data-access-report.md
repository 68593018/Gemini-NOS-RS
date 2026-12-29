# RS-T17 强类型公共表访问

[版本、环境与复现](RS-T17-verification.md) · [实现](../../prototypes/rs-t17/platform/src/data.rs) · [测试](../../prototypes/rs-t17/platform/tests/public.rs) · [结果](evidence/RS-T17/workspace.log)

## 数据流与边界

原 [Data Core](../../crates/platform/src/data/) 用 TableSpec 固定 Key 和 Entry，Storage 提供精确访问与未指定顺序的迭代。share_table 产生唯一 WriteHandle 和可克隆 ReadHandle。共享表内部仍有 RwLock、版本和订阅者。原型直接复用这些实现。

|生产者|表与后端|消费者|实验计算|
|---|---|---|---|
|Interface|InterfaceTable，HashMap|Route|每 10 ms 递增序号 n|
|Route|RibTable，BTreeMap 适配器|Forwarding|读取接口值，写入 2n|
|Forwarding|FibTable，HashMap|验证日志|读取 RIB，写入 2n+1|

Forwarding 日志验证写入路径的输入及计算结果，未另设独立 FIB 消费者。模型只使用单键模拟更新，不能推断真实选路或内核收敛性能。

Init 阶段生产者选择后端，向本实例 Tables 登记名称、TypeId 和擦除后的只读能力。目录只存 Reader，唯一写句柄由创建者接收。消费者可以先声明所需表。prepare 消费 Tables 并逐项检查，冻结后不再开放创建接口。Start 用私有字段的请求取回 Reader。消费者只依赖表类型，Product 不知道表或 Storage。

|检查时机|保证|边界|
|---|---|---|
|编译期|Key、Entry、Storage 关联类型匹配，OrderedRequest 和普通 Request 分离，有序键满足 Ord，返回 Reader 没有写方法|基础适配器还要求键可克隆及可哈希、值可克隆，未覆盖所有泛型后端|
|注册|名称重复返回 Duplicate，同名异型返回 NameConflict，Writer 退出也不能二次创建|按实例一次注册，无热替换|
|准备|检查缺失、同名异型及有序能力，HashMap 对有序请求返回 Unordered|声明正确性取决于调用者，未声明的依赖不会自动推导|
|获取|Weak 指针身份匹配实例，按名查找并安全 downcast，复制 Arc|不限制同进程可信 Init 主动申请其他公共表，也不撤销已发出的 Reader|
|热路径|直接通过 Arc 动态分发到 ReadHandle，不再访问目录，可销毁目录后继续读|仍有表锁、值克隆及分发成本。订阅 next 使用装箱 Future|

类型擦除只发生在私有目录边界。没有公开 Any、字节 KV、Writer 查找或 unsafe。Init 准入是可信代码约定，未做逐 Crate ACL。正式引入时应规定谁能声明公共表和哪些消费方可以申请能力。敏感表继续显式注入。

## 后端与异常证据

- 两个后端共用同一套 exercise。慢订阅容量 1 溢出，快订阅容量 4 获得两键及版本 2。慢订阅 Resync 恢复两项，删除后先收到版本 3，再收到 Closed。Writer 退出后仍能读取最后状态。
- BTreeMap 依次写入 5、2、9、1，ascending 返回 1、2、5、9 和版本 4。HashMap 没有排序回退。初版普通请求可直接取有序能力，最终版以独立请求类型阻断，编译反例已通过。当前有序适配器内部固定 Tree，支持升序全表访问。区间、LPM、其他有序后端及长回调锁影响仍待验证。
- 同表名不同实例分别读出独立值，跨实例请求返回 WrongInstance。目录释放后既有 Reader 仍观察到后续写入。未注册私有 Map 不可查。prepare 失败后探针引用数从 2 回到 1。多 Reader 竞争见[性能报告](RS-T17-performance-report.md)。

## 建议

共享范围小、固定依赖、需要借用大对象的路径继续直接注入 ReadHandle。多个产品复用且消费方较多的公共小表可以试用实例目录，启动时获取并缓存。保留生产泛型层，按能力增设薄适配器。若订阅成本敏感，先测批量合并、具体类型订阅和减少逐次分配的实现，再决定是否迁移。
