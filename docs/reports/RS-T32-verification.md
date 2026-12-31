# RS-T32 验收矩阵

以下编号属于 T32。T31 V32 仍为 FAIL。[证据目录](evidence/RS-T32) 中的 [raw.tar.gz](evidence/RS-T32/raw.tar.gz) 解压后以 raw/ 为根。F 指 final/，H 指 history/。源码路径相对仓库。CI 作业、原始响应和测试命令可按 [README](../../tools/t32/README.md) 复核。

|编号|条件|方法|实际结果|原始证据|结论|
|---|---|---|---|---|---|
|V1|T31 最终提交与 CI 一致|核对远端及 jobs|da47470，52874402611 双成功|t31.json、refs|PASS|
|V2|保持历史未关闭事项|比对 T31 矩阵和审核记录|V2、V45 仍未验证，V32 仍失败，无新专项|RS-T31-verification.md、RS-T31-architecture-review.md|PASS|
|V3|main 快进并通过双架构|比对引用、SHA 和 jobs|5334484 → da47470，52878026483 双成功|main.json、refs|PASS|
|V4|T32 从正确基线独立开发|检查祖先、差异与远端|main 保持 da47470|boundary、raw/refs|PASS|
|V5|单一静态声明|检查命令头、参数、帮助与绑定|33 条声明覆盖 39 种输入|crates/syscomp/management/src/cli/mod.rs、三份业务 cli.rs、F/compat|PASS|
|V6|模式与会话匹配|执行配置、选接口、退出和提交|父模式命令可用，退出逐级生效|F/functional|PASS|
|V7|重复注册失败|同批两次 ADD|整批拒绝，目录未污染|F/units|PASS|
|V8|歧义不随机分发|重叠模式注册、固定词与参数同位置|冲突拒绝，status 为固定词|F/units、F/functional|PASS|
|V9|未选配不可见|各 feature 单测检查 help、Tab、resolve|四种 feature 的帮助、补全与匹配断言通过|H/verify.log|PASS|
|V10|保持产品装配边界|比对 Product 和选配依赖闭包|产品零改动，16 种闭包全部通过|boundary、H/selections.log|PASS|
|V11|合法与非法命令隔离|正常输入、未知词和非法枚举|合法执行，错误后会话继续|F/functional|PASS|
|V12|缺参提示|省略接口名、网关、版本|显示 NAME、GATEWAY、版本提示|F/functional、H/verify.log|PASS|
|V13|地址、前缀、名称及字符串|检查合法值与坏地址、/40、斜线名称|类型和格式按声明校验|F/units、F/functional|PASS|
|V14|范围、枚举、可选尾参|MTU 边界、枚举缩写、带和不带前缀|越界拒绝，尾参可省|F/units、F/functional|PASS|
|V15|命令和参数帮助|比较 help 与 ? 并查看 mtu ?|同模式内容一致，显示范围|F/functional|PASS|
|V16|Tab 与模式一致|伪终端按键及连接内切换模式|实际补齐命令并恢复终端|F/functional|PASS|
|V17|接口配置和查询|候选增删、状态和失败查询|经 Candidate、Query，错误隔离|F/functional、F/association|PASS|
|V18|静态路由和 RIB|静态增删、前缀、候选、状态|Route 分支执行成功|F/compat、F/scale|PASS|
|V19|FIB 和下发诊断|核查 FIB 与三种报告|Forwarding 分支成功|F/compat、F/diff-fwd|PASS|
|V20|配置事务|冲突、撤销、历史及回滚|跨域历史、冲突重试、保存失败隔离通过|F/product.log、F/compat|PASS|
|V21|保存与恢复|A 保存 B 启动、旧文件转换|A/B Running 一致，旧文件转换保留版本和原件|F/compat、F/conversion.log|PASS|
|V22|迁移完整|按迁移表逐行执行|A、B 各 39 种成功|F/compat|PASS|
|V23|只读产品身份|查询 show version|来自注入字符串|F/functional、server.rs|PASS|
|V24|系统状态来源分离|检查调用链和输出|先取版本再分别调用三个业务摘要|F/compat、cli/mod.rs|PASS|
|V25|无通用表读写能力|检查依赖、表和句柄引用|框架无依赖，业务表仅由业务管理|boundary|PASS|
|V26|无新增采集与调度|检查平台、产品和会话差异|均无改动，未新增采集器|boundary|PASS|
|V27|单会话与四会话并发|连续查询及四种不同查询|各档均完成，四连接混合和连续请求成功|perf、F/functional|PASS|
|V28|错误、正常退出和异常断开|非法词、业务失败、半帧断开|其他连接正常，未提交配置丢弃|F/functional|PASS|
|V29|1K、10K 与接口规模分段计时|一预热和五轮 A/B|1024 配置口，两档路由，108 组含预热原始批次|trace、perf、links、performance.csv|PASS|
|V30|稳定退化审查|逐轮比较吞吐、延迟和资源|服务端固定增量已定位，四会话吞吐未稳定退化超过 10%|performance.csv、性能报告|PASS|
|V31|历史入口及产品构建|T27 → T22 → T19 与 Verify|历史入口 21/21，选配 16/16|H/results、H/verify.log、H/selections.log|PASS|
|V32|三域增量正确性|接口 500 批及重放、Route 512 批、Forwarding 1000 批及 ACK|三域比对、ACK 与重放通过，T31 V32 仍 FAIL|F/diff、F/replay-if、F/replay、F/diff-fwd、F/ack|PASS|
|V33|万路由单条增删改|真实组网比对 RIB、FIB、内核|三项均收敛，含冷启及全表查询|F/scale|PASS|
|V34|五种 Runtime 与真实转发|smoke 和三路由器两主机双向流量|五种模式和双向 Ping、TCP、UDP 通过|H/runtime-*.log、H/topology.log|PASS|
|V35|双模式混合长稳与 100 次重启|四读并发更新、检查任务和内核退出|600.11/600.03 秒，各重启 50 次，残留 0|F/soak-*、F/stability.md|PASS|
|V36|格式、Clippy 及工作区测试|执行 verify.sh|四组各 186 项，格式和两次 Clippy 通过|H/verify.log|PASS|
|V37|ARM64 CI|核对 Verify 的 SHA 和结论|cb7937f，52879507129 作业 163704487145 成功|ci.json|PASS|
|V38|x86_64 CI|核对 Verify 的 SHA 和结论|cb7937f，52879507129 作业 163704487574 成功|ci.json|PASS|
|V39|九份报告、架构与示例|核对文件并用 rustc 编译两例|九份报告齐全，两例独立编译通过|F/examples、docs/architecture/software-architecture.md|PASS|
|V40|证据可复算与交付可追溯|验哈希、重算、核对远端|解包复算一致，已核对 cb7937f 双通过，归档提交另见回执|SHA256SUMS、raw/refs、交付回执|PASS|
