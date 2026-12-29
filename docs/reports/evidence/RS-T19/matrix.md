|编号|验证内容|结果|证据|
|---|---|---|---|
|V1|基线快进与双架构 main|PASS|baseline.log main.json t18.json|
|V2|Contract 与 Platform 边界|PASS|trees audit.log|
|V3|Basic 原接口|PASS|audit.log verify.log|
|V4|Ordered 接口|PASS|capabilities.log|
|V5|Prefix 接口|PASS|capabilities.log|
|V6|32 与 128 位规范键|PASS|capabilities.log|
|V7|独立及双能力|PASS|capabilities.log|
|V8|无能力拒绝|PASS|compile.log capabilities.log|
|V9|公共表创建|PASS|public-test.log|
|V10|同规格重复注册|PASS|public-test.log|
|V11|同名异型|PASS|public-test.log|
|V12|缺表|PASS|public-test.log|
|V13|准备阶段能力检查|PASS|capabilities.log|
|V14|多实例隔离|PASS|public-test.log soak-multi.log|
|V15|跨实例请求|PASS|public-test.log|
|V16|冻结|PASS|compile.log|
|V17|获取及缓存|PASS|public-test.log|
|V18|无目录查询路径|PASS|public-test.log reader.rs|
|V19|唯一 Writer|PASS|compile.log public-test.log|
|V20|只读权限|PASS|compile.log|
|V21|私有表隔离|PASS|public-test.log|
|V22|不可克隆值|PASS|public-test.log compile.log|
|V23|引用不能逃逸|PASS|compile.log|
|V24|借用不能跨 await|PASS|compile.log|
|V25|Basic 类型擦除|PASS|public-test.log capabilities.log|
|V26|Ordered 类型擦除|PASS|capabilities.log|
|V27|Prefix 类型擦除|PASS|capabilities.log|
|V28|范围与后继|PASS|capabilities.log|
|V29|删游标分页|PASS|capabilities.log|
|V30|初始同步|PASS|public-test.log|
|V31|单写版本|PASS|public-test.log|
|V32|批量可见性|PASS|public-release.log soak-multi.log|
|V33|同键合并|PASS|public-test.log|
|V34|独立通知|PASS|public-test.log|
|V35|溢出恢复|PASS|public-test.log soak-current.log|
|V36|单次及批中回绕|PASS|public-release.log|
|V37|等待取消|PASS|public-test.log|
|V38|写端退出|PASS|public-test.log|
|V39|句柄寿命|PASS|public-test.log|
|V40|无逐次等待装箱|PASS|alloc.log subscription.rs|
|V41|多线程读写|PASS|public-release.log soak-multi.log|
|V42|原泛型接口|PASS|audit.log verify.log|
|V43|M1 完整回归|PASS|verify.log|
|V44|M0～M2 及启动兼容|PASS|verify.log results startup.log archive.log|
|V45|三路由器两主机|PASS|topology.log|
|V46|性能实测|CONDITIONAL|summary.jsonl directory.jsonl|
|V47|持续稳定性|PASS|soak-current.log soak-multi.log|
|V48|ARM64 CI|PASS|code-ci.json|
|V49|x86_64 CI|PASS|code-ci.json|
|V50|报告及证据|PASS|RS-T19-*.md|
