# RS-T31 兼容性与回归范围

## 边界

相对 53344841，production 列出的生产差异仅限 Interface 和 Platform Linux。公共 InterfaceTable、InterfaceConfigTable、State、Settings、Report、Query、Storage、Config Center、CLI 语义、产品装配、Patricia、Route 和 Forwarding 未改。Verify 推送分支增加 rs-t31，保留原矩阵和历史检查。未引入新依赖或改变 1024 配置键上限。Linux addresses(Some) 改用严格索引过滤，不支持该功能的内核未验证。

## 核验依据

- [Verify 52871094201](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52871094201) 在 1c8aad97 两架构均成功。工作区、Linux、Interface、Route、Forwarding、管理、产品、M2、运行模式、配置历史、存储及回放步骤见 [CI 作业明细](evidence/RS-T31/ci.json)。
- 本地使用 tools/t31/regress.sh 调用 scripts/t27.sh 和 scripts/t22-regression.sh，后者运行 scripts/t19-regression.sh。覆盖 workspace、选配树、能力、公开 API、编译探针、网络命名空间、历史启动文件、配置转换、五种运行模式与三路由器两主机。历史入口 21 项全部通过。原始结果在 [归档](evidence/RS-T31/raw.tar.gz) regression/history 下，附 regression/complexity.log、replay、prefix 和 ack。历史完整回归按仓库现有入口界定，没有重新执行每个里程碑全部历史性能与浸泡试验。
- extra 核验接口溢出及重建，association 核验备用出口与无关接口，diff 与 replayed 保存逐批对照。renumber、renumber-A 的失败在历史套件之外。架构审核须同时检查这些文件。
- 所有未关闭事项见[已知限制](RS-T31-known-limitations.md)。旧接口主地址更换会出现内核与 FIB 分离，未通过放宽断言、改变所有权或修改禁止目录来消除失败。
