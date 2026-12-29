# RS-T18 依赖边界

图中省略 nos- 前缀、第三方库和开发依赖，箭头指向直接依赖。两图均按完整 Router 展开。

## RS-T16

```text
router → management, network, model, platform
management → network, model, platform
network → model, platform
model → contract
platform → contract
```

原包内 Feature 选择业务。model/route 连带 interface，network/forwarding 连带 route。Running 和测试 fixture 也在聚合 Model 中。[旧树](evidence/RS-T18/before/tree)及[旧元数据](evidence/RS-T18/before/meta.json)保留 Feature 明细。

## RS-T18

```text
router → management, platform, interface, route, forwarding,
         model-interface, model-route, model-forwarding
management → contract, platform, model-interface, model-route,
             interface, route, forwarding
interface → platform, model-interface
route → platform, model-interface, model-route
forwarding → platform, route, model-route, model-forwarding
model-forwarding → contract, model-route
model-interface → contract
model-route → contract
platform → contract
```

Interface 报告与表规格满足 Route 的输入需求，因此 Route 不需要接口实现。Forwarding 订阅 Route 状态。三个实现不依赖 Management。Contract 无依赖。各包按上图可拓扑排序，[元数据检查](evidence/RS-T18/boundaries.log)覆盖可选、构建和测试边。开发依赖中的 Interface 用于 Forwarding 集成示例，Route 与 Interface 的组合测试 route-check 由 Router 承载，route-scale 仍在 Route。management-check 单独使用转发模型。Router 的测试 fixture 直接依赖 Contract。

## 独立编译

执行 `python3 scripts/t18-build.py target/verification/selections`。逐项调用 cargo tree 的 normal,build 图并断言本地包精确集合与 Netlink 选配，再运行 cargo build --locked。完整结果见[编译日志](evidence/RS-T18/selections.log)、[新树与各组合](evidence/RS-T18/after/)和[新元数据](evidence/RS-T18/after/meta.json)。

|选择|业务实现闭包|Netlink|
|---|---|---|
|Contract、Platform 默认、三个独立 Model|无|无|
|Platform linux-access|无|有|
|Interface 或 Management interface|Interface|有|
|Route 或 Management route|Route|无|
|Forwarding 或 Management forwarding|Forwarding、Route|有|
|Management client 或 server|无|无|
|Management 三域或 Router|全部|有|

CLI client 仅引入 Management 和第三方库。Route 另在 [wasm32-wasip1](evidence/RS-T18/route-wasi.log) 上编译，验证不依赖 Linux。该检查仅验证库的可编译性。完整产品的 [Feature 图](evidence/RS-T18/after/router.features)未启用 test-support。Cargo.lock 的 44 项第三方包及其版本、来源、校验和保持一致，包含目标专用和不同版本的包。

## 过渡路径

保留原 CLI 定义与业务 Query 调用，server 只开启通用能力，按域增加 Query。RS-T33 将公共 CLI 能力放到 Platform、命令与 Handler 放回业务，移除 Management 到实现的依赖。RS-T35 再处理自动装配。本次保持 Router 显式装配、原参数和默认运行方式。
