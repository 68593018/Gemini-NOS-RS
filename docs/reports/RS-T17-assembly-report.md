# RS-T17 装配与生命周期

[版本、环境与复现](RS-T17-verification.md) · [原型](../../prototypes/rs-t17/) · [构建实录](evidence/RS-T17/final/build.log) · [进程实录](evidence/RS-T17/final/process.jsonl)

## 基线与方案选择

生产 [Router](../../products/router/src/product.rs) 在 run 内创建 Interface、RIB、FIB，向各 Manager 和 Management 传递句柄，显式保留停止通道与任务。其 [main](../../products/router/src/main.rs) 构造 Tokio Runtime。原型只替代实验产品的装配过程，未迁移套接字、权限检查、配置恢复或真实转发。

|方案|入口与顺序|工程代价|本次证据|
|---|---|---|---|
|A 声明式宏|在调用点列出入口，由宏展开局部变量与逆序收尾|容易定位编译错误，无额外解释器。宏不能自行枚举 Cargo 已启用的直接依赖，需维护调用清单及 cfg|设计对照，未运行|
|B 构建期生成|Cargo 传递直接依赖标记，生成确定顺序的 Rust 调用|需维护构建脚本、元数据约定、Python 和诊断。编译器仍检查具体函数类型|两产品实际编译、裁剪和运行|
|C 链接期注册|依靠段或静态注册项收集入口，另行排序|需处理未引用库、段保留、跨目标链接、LTO、传递依赖误收集和异构状态擦除|风险分析，未做链接原型|

要求只改产品清单时，建议在受控 Workspace 内试用 B。若产品数量少且允许显式列一次入口，A 的维护成本更低。C 没有消除排序和所有权问题。

## 如何确定实际选配

1. 自愿提供入口的包声明唯一 links、共享 [announce.rs](../../prototypes/rs-t17/announce.rs) 并在 package.metadata.t17 提供函数名。普通库无需声明。构建脚本通过 cargo::metadata 发送清单目录。
2. [生成器](../../prototypes/rs-t17/build/generate.py) 从 Product 构建环境中的 DEP_*_T17_PATH 取候选。Cargo 先处理 optional、feature 及 target。生成器不根据锁文件或所有清单项猜测启用状态。它读取根和产品清单解析 workspace 继承、package 改名、连字符到下划线的 Rust 路径映射，校验标记和入口。构建过程没有递归 Cargo。独立测试在外部执行 cargo tree 并核对 compiler-artifact。
3. 只对已选入口做 after 拓扑排序，同层按包名排序。重复、别名歧义和环返回构建错误。after 仅表达相对顺序，真正缺少输入表由 prepare 报错。Rust 编译器检查生成的路径及函数签名。
4. 两个 [build.rs](../../prototypes/rs-t17/full/build.rs) 和 [main.rs](../../prototypes/rs-t17/full/src/main.rs) 分别逐字相同。构建依赖监听生成器和清单，输出写入 OUT_DIR。Cargo 图或 feature 改变时重新构建对应单元。对已有入口，改产品 Cargo.toml 即可，锁文件可能随依赖图更新。新增包本身仍需接入入口约定。

|实际试验|观察|
|---|---|
|Edge|只启动 Interface。直接依赖 Model 无入口，Windows 条件 View 在 Linux 缺席|
|Full|Linux View 只 Init。Route 通过 selection 别名调用。启用 dataplane 后有 Forwarding，关闭默认特性后没有|
|同目录增量|重复构建无新编译产物。去掉直接 Interface 后，View 仍间接使用它，未调用其 Init，prepare 报 Missing("InterfaceTable")，无 Start。换别名再恢复成功|
|离线、裁剪|预取依赖后在临时目录构建并执行 Debug、Release、ThinLTO。核对编译事件、依赖树、运行入口及 thin 二进制 show fib 字符串。字符串只是辅助证据|

## 所有权与停止

生成代码先安装信号监听，再调用全部 Init。Interface 返回唯一写句柄，Route 返回含请求与有序表写句柄的 State，Forwarding 返回二元组，View 直接声明模拟配置和命令。prepare 消费注册状态。Start 获取 Reader 并将写句柄 move 给任务。Platform 不持有业务对象，生成代码为每次 Start 保留本地 Option。无统一业务 Trait、全局对象表或任务管理器。

正常 SIGINT/SIGTERM 或每 20 ms 检查到提前退出后，按 Forwarding、Route、Interface 逐个发送 oneshot 并等待 JoinHandle。已有错误不会跳过后续 join。Init 失败靠作用域析构，Forwarding Start 失败只回收已启动的 Route 与 Interface。Interface 第五次写入时注入错误，进程非零退出且回收全部任务。Runtime 销毁前检查存活任务，进程测试另核对退出码与顺序。

## 适用边界

- links 占用全图唯一名称，已有原生链接用途、多版本、特殊 lib 名、跨 target 不同别名及同名多来源不能视为已支持。标记只约定用于直接普通依赖，build/dev 同名混用未覆盖。生成器假设产品位于 Workspace 下一层，依赖可信本地包。缺失标记的包会像普通库一样跳过，需要独立清单检查。
- Linux 的两个目标均实际验证。Windows 分支仅验证在 Linux 被排除。未验证交叉编译、全量 FatLTO、发布打包或无缓存首次离线下载。
- after 由作者维护，未从读写关系推导。任务主动返回错误已测，永久阻塞、panic 连锁和多任务局部启动失败未验证。join 没有退出期限，后续的 5 秒存活检查不能覆盖阻塞的 join。仅 Init 的入口按无持久返回状态约定使用。配置和 CLI 只做名称声明。
