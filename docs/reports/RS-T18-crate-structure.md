# RS-T18 工程结构与规模

正式 Workspace 从 6 个成员变为 10 个。每个成员各提供一个主库或产品二进制，另有 Management 的 nos-cli，故按正式库和二进制 target 统计为 7 → 11。prototypes/rs-t17 保持独立，未加入成员列表。scripts 存放自动化，tools 存放示例和测量入口。根目录 Cargo.toml、Cargo.lock 统一管理正式工程。

## 调整前

|目录|包|src 行|生产行|公开声明|
|---|---|---:|---:|---:|
|crates/contract|nos-contract|18|18|2|
|crates/platform|nos-platform|2607|2035|106|
|crates/model|nos-model|408|248|25|
|crates/network|nos-network|1906|1447|60|
|crates/management|nos-management|1011|921|19|
|products/router|nos-router|518|425|4|
|合计|6|6468|5094|216|

## 调整后

|目录|包|职责|src 行|生产行|公开声明|
|---|---|---|---:|---:|---:|
|crates/contract|nos-contract|TableSpec、Validate|18|18|2|
|crates/platform|nos-platform|Data Core、Config、Linux Access|2607|2035|106|
|crates/model/network/interface|nos-model-interface|接口配置、表与同步报告|180|122|11|
|crates/model/router/route|nos-model-route|Prefix、静态路由、RIB|154|102|12|
|crates/model/router/forwarding|nos-model-forwarding|已确认路径、FIB|45|19|2|
|crates/network/interface|nos-interface|链路、地址和状态协调|507|452|11|
|crates/router/route|nos-route|路由计算、优选与查询|498|407|20|
|crates/router/forwarding|nos-forwarding|内核路由协调与所有权|866|546|22|
|crates/syscomp/management|nos-management|UDS、CLI、服务端 Running|1035|945|21|
|products/router|nos-router|参数、Runtime、装配与退出|523|430|4|
|合计|10||6433|5076|211|

[统计脚本](evidence/RS-T18/inventory.py)和[结果](evidence/RS-T18/inventory.log)以 src 下 Rust 物理行为准，含空行与注释。生产口径排除专用测试模块、fixture 和 test-support，包含可选能力。公开声明计数覆盖 pub 类型、函数、常量、模块和重导出，按声明计，不展开字段、宏和重导出列表，不代表可达 API 的精确数量。模块移除会减少声明数。

## 迁移账目

对 main 使用 Git 重命名检测，范围限定为根清单、锁文件、crates、products、tools。47 个文件变动，359 行加入、258 行移除。22 个重命名中 5 个逐字不变，17 个伴随编辑。另有 9 个新增、5 个删除及 11 个原地编辑。剔除根清单与锁文件后为 +293/−246。原型归档、报告、脚本和证据独立统计，不计作业务增量。

主要编辑为 Rust use、跨包路径、Feature 和测试入口。Running 与 fixture 从原 lib.rs 分离，原聚合模块声明删除。测试注入接口的调整见[模型迁移](RS-T18-model-migration.md)。算法核对见[原始差异](evidence/RS-T18/migration.patch.gz)与[移动明细](evidence/RS-T18/moves.log)。构建耗时与文件大小见[性能对照](RS-T18-performance-report.md)。
