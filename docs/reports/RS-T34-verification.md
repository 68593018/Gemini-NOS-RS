# RS-T34 验收矩阵

本次 39 PASS，0 FAIL，1 NOT VERIFIED。V33 已完成查询与更新测试，无法确认性能无明显退化。证据列短路径以 [原始包](evidence/RS-T34/raw.tar.gz) 的 raw/ 为根，JSON 位于[证据目录](evidence/RS-T34)。[复验入口](../../tools/t34/README.md)。V 编号仅评价本轮，历史 V32 见 V4。

|编号|验收条件|方法|实测或审计结果|原始证据|判定|
|---|---|---|---|---|---|
|V1|T33 审核及基线一致|核准 SHA 与两个原生 job|CONDITIONAL READY，52917767309 双通过|t33.json、[审核](RS-T33-architecture-review.md)|PASS|
|V2|main 快进|检查祖先及远端 refs|e11e651 → e97b8b8，无合并提交|refs、[提交对比](https://github.com/68593018/Gemini-NOS-RS/compare/e11e651...e97b8b8)|PASS|
|V3|合入后双架构和关闭|核对 main run 的 SHA、jobs|52922021063 双通过，CLOSED WITH KNOWN LIMITATIONS|main.json|PASS|
|V4|限制、T34 基线保留|逐项比对裁决和父提交|T31 V32 FAIL，V2/V45 未验，分页与升级限制继承，父提交 e97b8b8|refs、[限制](RS-T34-known-limitations.md)、[实现](https://github.com/68593018/Gemini-NOS-RS/commit/3af8a92)|PASS|
|V5|完整装配链|从 main 跟踪到 drain|配置恢复、绑定、四任务及退出均列出|[审计](RS-T34-product-audit.md)、[源码](RS-T34-assembly-design.md)|PASS|
|V6|全部表与选型清单|核对工厂和配置注册|三张运行表、两张持久表，Trie 原已独立选择|audit、[清单](RS-T34-product-audit.md)|PASS|
|V7|明确依赖和生命周期|核对 Cargo、watch 与 join|两条显式上游连接，四任务逆序停止|[图及源码](RS-T34-assembly-design.md)|PASS|
|V8|参考 C/C++ 职责|查看 box-router 和 RibMgr|选配与私有初始化分离，未移植框架|[审计末节](RS-T34-product-audit.md)|PASS|
|V9|Interface 自建表|检查 prepare 和 reader|独占默认表写者，外部只读|audit、edges、[实现](../../crates/network/interface/src/lib.rs)|PASS|
|V10|Interface 订阅和增量|运行 T31 差分及回放|500 事件两遍，替代路径、重建通过|extra/diff、extra/replay-if、extra/association|PASS|
|V11|RIB 自主选型|核对 prepare 到 create_rib|Route 内创建 Patricia 读写对|audit、[实现](../../crates/router/route/src/lib.rs)|PASS|
|V12|静态配置及接口订阅|运行 incremental_replay|512 步与参考计算一致|extra/replay|PASS|
|V13|FIB 自主选型|跟踪 prepare 到 create_fib|独立 Patricia，写者不经过产品|audit、[实现](../../crates/router/forwarding/src/lib.rs)|PASS|
|V14|下发与重放|比对 CLI、独立内核 dump、注入 ACK 丢失|两遍各 1,000 事件，ACK 丢失恢复通过|extra/diff-fwd、extra/replay-fwd、extra/ack|PASS|
|V15|唯一写者|负向编译 clone、move、写 reader|三类误用均被拒绝|history/compile.log、edges|PASS|
|V16|公共层边界|比对 Git 树和正常依赖|Platform、Model、Contract、算法文件无变更|[实现 diff](https://github.com/68593018/Gemini-NOS-RS/commit/3af8a92)、audit|PASS|
|V17|强类型连接|正向控制及错误输入|错 reader、配置 E0308，缺上游 E0061|edges|PASS|
|V18|最小及独立业务构建|检查历史闭包和构建|16 项构建和依赖闭包相符|history/selections.log、history/trees|PASS|
|V19|Management 合法域组合|检查帮助、解析及补全|8 种域集合的命令可见性符合选择|features|PASS|
|V20|无未选业务副作用|检查空恢复、保存表头和任务创建位置|8 组保存并恢复，表头与选配精确相符，准备未派生任务|features、minimal、assembly、[选配](RS-T34-feature-selection.md)|PASS|
|V21|拒绝非法组合|Cargo 未定义 feature 和缺上游编译|3 个未定义 feature 被拒，缺上游 E0061|features、edges|PASS|
|V22|保留声明式 CLI|运行双版迁移清单及真实终端|A、B 各 39，Running 一致|extra/compat、extra/functional|PASS|
|V23|事务和历史恢复|转换、候选提交、保存、重启|跨表事务、旧格式转换、冷恢复与未保存变更丢弃均通过|conversion.log、public.log、product.log、history/startup.log|PASS|
|V24|上游未就绪|先启动下游，注入故障|Waiting、Lost，无虚假确认|assembly、[测试](../../products/router/tests/assembly34.rs)|PASS|
|V25|初始化或部分启动失败|非法路径、工厂错误、两次重建|下游观察 Stopped，关停并 join|assembly|PASS|
|V26|正常退出无残留|重复启停与 drain 检查|各重启 50 次，退出残留任务 0|soak-current、soak-2|PASS|
|V27|量化装配变化|按源码区间统计|生产 437→409，准备连接 37→18|audit|PASS|
|V28|减少内部耦合|检查写者流转及生产依赖|三写者→零，三个直接 Model 依赖移入 dev|audit、[清单](../../products/router/Cargo.toml)|PASS|
|V29|无公共装配层|比较成员和根模块公开函数|11→11，38→43，五个新增方法均由实际路径调用|audit、[对照](RS-T34-assembly-design.md)|PASS|
|V30|评估接入成本|按 OSPF 列修改点|含模型、配置、查询、CLI、启停和候选输入边界|[示例](RS-T34-business-initialization.md)|PASS|
|V31|冷启动及资源|三组各一预热五轮配对|1 路由监听 0.659→0.560 ms，10K RSS 增 3.2%，PSS 增 3.6%|combined.md、binaries|PASS|
|V32|10K 恢复及单写|相同 Startup，核对版本及内核|10K FIB 161.40→159.28 ms，独立增删改变化均不足 2%|combined.md、extra/scale|PASS|
|V33|四读与更新|混合全读、首帧及并发提交|首帧 0.852→0.829 ms，并发新增 +13.7%，独立复核未复现，原因未定|perf、perf2、perf3、combined.md、polls、poll-stats|NOT VERIFIED|
|V34|五种 Runtime|分别 smoke|current、1、2、4、auto 全通过|history/runtime-*.log|PASS|
|V35|两组 600 秒混合|T29 并发压力和终态校验|600.02 和 600.03 秒，2854 和 2846 轮|stability.md、soak-current、soak-2|PASS|
|V36|历史入口、分页与拓扑|T19、T22、T27～33、独立 netns|21/21，三路由器双向 Ping、TCP、UDP，分页与停读断开通过|history/results、history/topology.log、extra/prefix、client、pause|PASS|
|V37|ARM64 CI|检查原生 job 及 SHA|52922355282，3af8a92，ubuntu-24.04-arm 成功|ci.json|PASS|
|V38|x86_64 CI|检查原生 job 及 SHA|52922355282，3af8a92，ubuntu-24.04 成功|ci.json|PASS|
|V39|工程和文档|fmt、Clippy、Workspace、核对九份报告和架构|工程全通过，九份报告、架构和完整源码对照齐全|history/verify.log、[架构](../architecture/software-architecture.md)|PASS|
|V40|证据可复核|解包并重算，校验源码及摘要|三份 CI 回执与归档摘要一致，重算汇总及分轮数据逐字节相同|SHA256SUMS、[复验](../../tools/t34/README.md)|PASS|
