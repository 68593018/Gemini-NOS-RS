# RS-T9 自动化验收

从仓库根目录运行以下命令。核验脚本需要 Python 3.11+，Namespace 脚本需要 Linux、sudo -n、iproute2、setpriv、timeout。权限失败直接返回非零。原始日志保存在 [evidence/RS-T9](evidence/RS-T9/)，CI 亦上传 verification-* 工件。

```bash
./scripts/verify.sh
./scripts/linux-test.sh
./scripts/linux-cleanup-check.sh
python3 scripts/audit-linux.py /path/to/advisory-db
python3 scripts/check-t9-delivery.py
# 推送并等待最终双架构工作流完成后传入对应 Run ID
python3 scripts/check-t9-delivery.py "$RUN_ID"
```

[基线](evidence/RS-T9/baseline.log)为 ce2ebc59a1689eb03c10b7a661586f28e22d9c77，[原 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52406786409)。本地与远端 main 一致后开始修改。[回归](evidence/RS-T9/regression.log)在实现提交前启动，记录的 HEAD 是基线，工作区含待提交实现。[实现提交 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52414300703) 与 [原始作业](evidence/RS-T9/ci.json) 对应 fc406d0d3bb16643c8f7e23643ef03d5af776360，两个 runner 的 verify.sh、Linux namespace integration 和日志上传均成功。最终归档提交以其独立工作流核验，避免在提交内嵌入自身哈希。

|项|结果|证据与判据|
|---|---|---|
|V1|PASS|原脚本 Debug、Release 均 79。check-linux.py 按测试名称及出现次数复核|
|V2|PASS|[版本与许可证](evidence/RS-T9/libraries.log)、[锁文件与 RustSec](evidence/RS-T9/audit.log)|
|V3|PASS|回归 normal,build 默认 8、启用 36，默认 Workspace 无 Netlink|
|V4|PASS|[真实内核日志 V4～V27](evidence/RS-T9/kernel.log)，连接、请求和 Drop。另有取消请求测试|
|V5|PASS|Veth 列表、名称、索引、MAC、MTU、管理与运行状态|
|V6|PASS|Up、Down 及重新启用后核对|
|V7|PASS|MTU 1420，ip link 独立核对并恢复 1500|
|V8|PASS|添加 192.0.2.1/24，按接口与全量查询、ip addr 核实|
|V9|PASS|先删次地址并核对主地址，再删除主地址|
|V10|PASS|非法 /33、重复添加、无接口、缺失删除、级联删除保护|
|V11|PASS|全表与表 1001，黑洞路由标记不支持|
|V12|PASS|协议 99、metric 17，独占添加与重复拒绝|
|V13|PASS|同键替换为 via 192.0.2.2，ip route 核对|
|V14|PASS|精确删除，重复删除失败|
|V15|PASS|表 1001 默认路由增查删，未操作宿主默认表|
|V16|PASS|表 254、协议 2 的 192.0.2.0/24 直连路由|
|V17|PASS|协议不匹配拒绝替换与删除，旧路径拒删，metric 18 邻项保留|
|V18|PASS|非法下一跳由内核拒绝，ARM64 errno 101|
|V19|PASS|ip 创建、删除 temp0，Veth 状态及属性通知|
|V20|PASS|AddressAdded、AddressDeleted|
|V21|PASS|RouteUpsert 新增与替换、RouteDeleted|
|V22|PASS|绑定后创建、查询时可见、读取通知前删除，顺序收到两事件并复查不存在|
|V23|PASS|真实积压 2,048 次 MTU 变更，ENOBUFS → Resync，再订阅查询。DUMP_INTR、截断使用合成报文，取消使用真实请求|
|V24|PASS|释放接收端 FD 恢复，重新订阅可用|
|V25|PASS|读取、反转、回读、恢复 ip_forward|
|V26|PASS|移除 CAP_NET_ADMIN 并降权，MTU 与转发写均返回 Permission|
|V27|PASS|独立 UUID、目标 namespace 标识、成功清理及[失败与超时注入](evidence/RS-T9/cleanup.log)|
|V28|PASS|[300 秒原始数据](evidence/RS-T9/stress.log)，100 对连接和 6,457 轮混合负载|
|V29|PASS|格式、Check、严格 Clippy、平台特性测试、默认和全特性 Debug/Release、文档、Router 运行|
|V30|PASS|本地 aarch64 与 ubuntu-24.04-arm 原生内核|
|V31|PASS|ubuntu-24.04 x86_64 原生内核，独立于本地交叉检查|
|V32|PASS|check-workspace.py 检查全部依赖边，check-linux.py 核对裁剪|
|V33|PASS|Roadmap 的业务选配与 RS-T15 限制检查|
|V34|PASS|变更路径、unsafe 禁令及生产代码检查，加人工范围复核|
|V35|PASS（实现提交）|实现已推送并匹配两项 CI 作业。归档提交另由 check-t9-delivery.py 带 Run ID 核验，结论见最终交付消息|

未在真实内核强制触发 Dump 中断。合成测试只证明检测与错误传播。未做 x86_64 长时间负载、SIGKILL 清理、跨命名空间动态切换和 RS-T6 性能矩阵。
