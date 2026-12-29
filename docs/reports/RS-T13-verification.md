# RS-T13 验收矩阵

在[证据目录](evidence/RS-T13/)中，B 为 [baseline.log](evidence/RS-T13/baseline.log)，R 为 [verify.log](evidence/RS-T13/verify.log)，F 为 [functional.log](evidence/RS-T13/functional.log)，K 为 [scale.log](evidence/RS-T13/scale.log)，S 为 [stress.log](evidence/RS-T13/stress.log)，C 为 [ci.log](evidence/RS-T13/ci.log)。F、K、S 的命令与实际断言见[集成脚本](../../scripts/management-test.py)。脚本仅在所有断言和清理成功后打印 PASS。

|编号|结果|证据及判据|
|---|---|---|
|V1|PASS|preflight.log 与 B 核对 f9854c6，原 CI [52426256863](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52426256863) 成功。R 的 97 preserved 逐名检查通过|
|V2|PASS|R check-workspace 校验六成员和直接依赖，inventory.log 核对变更范围|
|V3|PASS|R 单独构建 nos-cli，F 三台空配置节点由独立进程访问|
|V4|PASS|F 三个 UDS 端点查询版本、配置和实际业务|
|V5|PASS|F framing，拆开前两个字节再合并下一帧，分别收到 ID 2 和 3。非法 JSON、缺 id、零长度、回应错 ID 均拒绝|
|V6|PASS|F 8193 字节长度拒绝、半帧超时、模拟服务无回应客户端超时。K slow response timeout 只读到部分帧|
|V7|PASS|F 16 条连接分别请求成功，第 17 条拒绝，释放后可继续访问|
|V8|PASS|F help 与 ? 相同，平常模式 exit 和伪终端非法命令后继续执行|
|V9|PASS|F -c、标准输入批量、错误中止、连接失败及退出码断言|
|V10|PASS|inventory.log 客户端只直接使用 serde、serde_json、Tokio。R client Network False Netlink False|
|V11|PASS|R 分别运行 server、interface、route、forwarding 的 selected_commands_only，核对实际 cargo tree|
|V12|PASS|F Candidate base=0，abort 后重入。abrupt 杀掉持有编辑的进程后仍可查询 Running|
|V13|PASS|F 三节点 commit 前两次检查 ip -4 addr 和 route 为空。并发编辑期间另一客户端查询已安装路径未变|
|V14|PASS|F 接口地址、MTU 1490、关闭与启用、no ip address 经 Query 及内核查验|
|V15|PASS|F 三台四条 Static，R1 删除及恢复后复查 Linux 与 FIB|
|V16|PASS|F 接口与静态在单个事务成为 Running version=1，两域报告同版本|
|V17|PASS|F 非法 MTU 与移除路由混合提交、非法网关均失败，比较完整 Running 未改变|
|V18|PASS|F 两个 nos-cli 同时编辑，赢家 MTU 生效，输家 Conflict，旧版本 rollback 亦被拒绝|
|V19|PASS|F 初始 abort 保持空内核配置，后续 save 搭配 abort 未更改 Running|
|V20|PASS|F show running-config 三台均显示实际提交值|
|V21|PASS|F Candidate version=0 和逐行加号差异，先查询再取消|
|V22|PASS|F Startup version=5 与当时 Running 比对，后续提交不改变 Startup，缺失和损坏报错|
|V23|PASS|F 未提交删除时 save 仍保存原路由，目录替代目标文件时报 IsADirectory|
|V24|PASS|F 回滚生成版本 5、7 等，FIB 再次安装且双向 Ping 恢复|
|V25|PASS|F 版本 12 已提交，absent0 随后 Failed。冲突时 Forwarding Ready 仍有未安装项|
|V26|PASS|F show interface 及 brief 展示 ifindex、Admin、Oper、MTU、MAC、IPv4 和应用状态，对照内核|
|V27|PASS|F absent0 absent Failed，原因 interface absent|
|V28|PASS|F 三台 Connected/Static 全表及 R1 指定目标，含出接口和下一跳|
|V29|PASS|F candidates 正常 Selected、断链 Unresolved，status 含配置、接口和 RIB 版本|
|V30|PASS|F FIB 全表数量 3/4/3，单项查询、table 254、protocol 242、metric 4242 与内核核对|
|V31|PASS（报告注入）|R separate_application_and_withdrawal_errors 构造真实 Report 类型，断言 Failed 原因、撤回错误和 Pending 过滤。真实内核安装和撤回拒绝经 CLI 端到端注入为 NOT VERIFIED|
|V32|PASS|F 已安装后外部替换成协议 77，CLI 显示 Conflict，独立检查外部行保持|
|V33|PASS|F 同一前缀 RIB 为 Static、FIB not found、differences 为 Conflict。R 验证 Pending 也属于差异|
|V34|PASS|F 三节点 system status、各域状态和版本。R 用 Lost 报告核对异常展示|
|V35|PASS|F socket mode 0600，R protect_active_stale_and_replaced_paths 拒绝普通文件、活动和残留 Socket、公开目录，并保留替换文件|
|V36|PASS|F 子进程编辑后被 kill，Running 和实际转发保持。模拟服务关闭返回 EOF|
|V37|PASS|F pause 在连接仍有编辑时停止，Socket 消失，双向 Ping 通过，重启后再次查 FIB|
|V38|PASS|F 五 Namespace、三组完整 CLI 配置和内核地址路由 dump|
|V39|PASS|F Host A 与 B 双向成功，删路由和 shutdown 后均断，恢复后均通|
|V40|PASS|F 两方向各发送并比较 65536 字节，接收端应答|
|V41|PASS|F 删除、回滚、shutdown、no shutdown、移除地址和回滚后均核对实际状态|
|V42|PASS|F 半帧期间另一连接可查。K 1/4/16 并发及慢读大响应时单独查询成功|
|V43|PASS|S 至少 300 秒，资源检查及循环次数见 [analysis.log](evidence/RS-T13/analysis.log)|
|V44|PASS|B、R、F、K、S 均在 Linux aarch64，另见 C 中 ARM64 原生作业|
|V45|PASS|C 中 x86_64 作业实际编译并在 Namespace 执行功能测试|
|V46|PASS|R 默认 79、全特性 99，Debug/Release，Clippy、文档和产品版本入口通过|
|V47|PASS|R 静态依赖检查、inventory.log 源码增量、Cargo.lock 同包集合。Network、Platform、产品源码无改动|
|V48|NOT VERIFIED|归档提交生成前无法核对自身 SHA 的 CI，最终 Git、双架构作业及 Clean 复核见交付消息|

## 复现

执行 scripts/verify.sh 并保留 target/verification 下日志。依次运行 scripts/management-test.sh functional、scale 和 stress，保存标准输出与错误，再向 python3 scripts/check-management.py 传入这三个日志文件。需要可免交互 sudo 的 Linux 测试机，具备 iproute2、ping 和 Python 3。CI 保留 Linux、Interface、Route、Forwarding 集成步骤，另跑 Management functional，日志作为每个原生 Runner 的制品上传。规模和长测在 ARM64 本机运行。
