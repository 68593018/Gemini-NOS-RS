# RS-T32 历史命令迁移

按 da47470 的 cli/mod.rs 及各分支展开别名、可选参数和枚举，得到 39 种可执行形式。33 条声明复用 4 个尾参数可选项和 1 组三选一枚举。迁移 39/39。Any 包含所有模式，Config 包含接口子模式。每行使用原关键字，参数名称沿用旧文档。验证输入及原始回显见 tools/t32/functional.py 与 raw/final/functional。

|编号|旧输入|新输入|模式|Crate 与分支|
|---|---|---|---|---|
|1|help|help|Any|Management · Help|
|2|?|?|Any|Management · Help|
|3|exit|exit|Any|Management · Exit|
|4|show version|show version|Any|Management · Version|
|5|show system status|show system status|Any|Management · System|
|6|configure terminal|configure terminal|Exec|Management · Begin|
|7|commit|commit|Config|Management · Commit|
|8|abort|abort|Config|Management · Abort|
|9|rollback|rollback|Any|Management · Previous|
|10|rollback VERSION|rollback VERSION|Any|Management · Previous|
|11|rollback to VERSION|rollback to VERSION|Any|Management · Restore|
|12|show configuration history|show configuration history|Any|Management · History|
|13|save|save|Any|Management · Save|
|14|show candidate-config|show candidate-config|Config|Management · Candidate|
|15|show running-config|show running-config|Any|Management · Running|
|16|show startup-config|show startup-config|Any|Management · Startup|
|17|show configuration diff|show configuration diff|Config|Management · Diff|
|18|interface NAME|interface NAME|Config|Interface · Select|
|19|no interface NAME|no interface NAME|Config|Interface · Remove|
|20|ip address IPv4/LEN|ip address IPv4/LEN|Interface|Interface · Add|
|21|no ip address IPv4/LEN|no ip address IPv4/LEN|Interface|Interface · Delete|
|22|mtu N|mtu N|Interface|Interface · Mtu|
|23|shutdown|shutdown|Interface|Interface · Down|
|24|no shutdown|no shutdown|Interface|Interface · Up|
|25|show interface|show interface|Any|Interface · Show|
|26|show interface NAME|show interface NAME|Any|Interface · Show|
|27|show interface status|show interface status|Any|Interface · Status|
|28|show ip interface brief|show ip interface brief|Any|Interface · Show|
|29|ip route PREFIX GATEWAY|ip route PREFIX GATEWAY|Config|Route · Add|
|30|no ip route PREFIX GATEWAY|no ip route PREFIX GATEWAY|Config|Route · Delete|
|31|show ip route|show ip route|Any|Route · Show|
|32|show ip route PREFIX|show ip route PREFIX|Any|Route · Show|
|33|show ip route candidates|show ip route candidates|Any|Route · Candidates|
|34|show ip route status|show ip route status|Any|Route · Status|
|35|show ip fib|show ip fib|Any|Forwarding · Fib|
|36|show ip fib PREFIX|show ip fib PREFIX|Any|Forwarding · Fib|
|37|show ip forwarding status|show ip forwarding status|Any|Forwarding · Report|
|38|show ip forwarding failures|show ip forwarding failures|Any|Forwarding · Report|
|39|show ip forwarding differences|show ip forwarding differences|Any|Forwarding · Report|

exit 依次退出接口、丢弃候选、结束会话。commit 和 rollback 保留已打开的配置上下文并退出接口上下文。status 仍优先于同名接口。静态前缀沿用 Prefix::new 清主机位。候选、提交、历史冲突、回滚和 Startup 内容格式沿用旧路径。无单独配置加载命令。客户端 --socket、-c、--help 与离线转换工具不属于设备命令。

有意变化是 help 和 ? 只列当前可执行命令，增加逐项说明、参数提示及 Tab。无效值会更早报错，部分缺参、模式及格式错误文字随之变化。业务查询正文未重新设计。验收按成功语义和失败类别核查，未对不稳定版本号、计数和所有错误文本执行逐字节比较。
