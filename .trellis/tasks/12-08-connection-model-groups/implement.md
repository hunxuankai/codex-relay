# 实施计划：连接档案与 CLI 模型分组

## 当前检查点

三个功能子任务完成实施和最终集成检查；`npm run check` 和普通构建均退出 0，详见 [发布验证记录](../12-08-connection-model-groups-release/validation.md)。v0.6.0 已于 `2026-12-08T07:43:40Z` 正式发布；Draft/公开审计、独立公钥验签、匿名下载、Latest 和历史清理均通过，详见 [发布证据](../12-08-connection-model-groups-release/release-evidence.md)。当前仅余同一任务范围的归档、会话日志和最终普通推送核验。

早期规划材料检查：当时 4 个任务均为 planning；13 份 Markdown、9 个本地链接、22 个源文件行号引用、12 项需求和 14 项验收映射通过结构核验。该记录仅描述规划阶段，不代表当前实施状态。

用户已明确要求“开始开发吧，开发完成后发布更新”，整体方案与实施、发布均已授权。核心实施/检查 inline；两个辅助 Agent 仅提供只读审查，修复、验证、规范和提交均由主会话完成。功能验收映射见 [acceptance.md](acceptance.md)。

## 任务顺序与完成标准

| 阶段 | 子任务 | 前置依赖 | 本阶段完成标准 |
| --- | --- | --- | --- |
| 1 | ../12-08-shared-connection-profiles/ | 已审阅整体方案并获实施授权 | 共享档案、迁移、关联、名称及全部引用自动同步；跨文件/原生环境协调门禁通过 |
| 2 | ../12-08-cli-model-discovery/ | 阶段 1 的档案及目标解析接口可用 | 单 URL 全 Key 获取、状态/取消/重试、版本校验及精确分组通过 |
| 3 | ../12-08-cli-group-launch-profiles/ | 阶段 1、2 完成 | 预览后应用每组一个 Profile，历史快照、重新分组与安全命令复制通过 |
| 4 | 父任务集成审查 | 三个子任务完成 | AC1—AC14 覆盖，规范/文档与关于一致，必要验证、提交及适用合并清理完成，全部相关提交已推送并核验 |

父任务拥有源需求、验收映射和最终集成；不替代子任务实施。依赖顺序写明于各子任务，不依靠树位置推断。实施开始、阶段切换和中断前更新各任务检查点。预计开发超过一小时，实施开始时按实际环境给出阶段与耗时区间；跨资源协调验证未完成前不作确定工期承诺。

## Red / Green / Refactor 切片

每次只推进一个行为切片：先以公开接口得到有效红色测试，再最小实现、重构并验证。输入变化只重跑受影响证据。

| 切片 | 公开边界 | 输入/操作与预期结果 | mock 边界 |
| --- | --- | --- | --- |
| 档案与绑定 | create_connection_profile、bind_global_connection、bind_cli_connection | 两个 URL、两把 Key 属同一稳定档案；多个入口独立选择；普通投影无 Key 值 | 真临时文件、真实服务；环境存储注入可控实现 |
| 自动同步 | save_connection_base_urls / save_connection_api_keys | 修改一个共享值，全部明确引用一起更新，其他选择不变；故障回到已验证原态或报告未知 | 不 mock 待验证事务；只注入写入、回读、提交和竞争失败 |
| 迁移与保护 | list_connection_profiles、管理保存、备份/恢复服务 | 旧版本读取不写；首次显式保存有备份，注释与未知字段保留；占用删除/同名未知文件拒绝 | 临时旧格式及目录；不读取真实用户文件 |
| 枚举 | start_cli_model_discovery、取消及结果投影 | 仅所选 URL 收到每把 Key 的请求；成功、空、失败、超时、取消可区分；晚响应不改新批次 | 真回环 HTTP；仅假 Key、受控延迟/响应和可控代理 |
| 分组 | 发现服务公开结果 | ID 反序/重复仍同组，大小写/集合差异分开，失败不与空列表归组 | 纯规则及服务结果；不以同一函数构造期望 |
| 组应用 | prepare_cli_model_groups、apply_cli_model_groups | 未应用不写；两把同列表 Key 只生成一个 Profile，选中 Key 与模型正确；所有目标预检和失败协调覆盖 | 真临时文件/事务，环境 fake；原生层仅隔离注册表子键 |
| 命令 | get_cli_model_group_command、UI 复制操作 | 已应用名称及所选模型对应一条命令；特殊 ID 安全处理；复制不写配置或泄漏 Key | IPC/剪贴板 mock，不启动真实 Codex |
| 刷新与历史 | 发现/应用/绑定公开投影 | 同集合保留受管身份，拆分/合并先预览，旧文件不删；来源变化使相关结果过期 | 真临时状态及受控批次，模拟跨事件晚响应 |

## 最低充分验证

实施前重新加载 testing/verification 和相关安全/领域规范。计划范围是 core 服务、受影响 Tauri 适配及主前端，不因提交/归档自动扩大到发布控制台、安装器或 updater。以下保留实施阶段检查入口；实际已执行范围与最终结果见上述发布验证记录：

- 档案/事务/原生环境/发现及组应用涉及共享核心逻辑：运行受影响 core lib 套件，`npm run test:rust:lib`；路径与配置写入增加 `npm run test:rust:path-safety`、`npm run test:rust:provider-workflow`。这些入口自带开发环境守卫，失败立即停止。
- Tauri AppState/命令和动态文件监控改动增加对应 package 单测；Rust 静态检查针对 `codex-relay-core`、`codex-relay`，先通过现有环境守卫，再用 `cargo fmt --manifest-path src-tauri/Cargo.toml -p codex-relay-core -p codex-relay -- --check` 及 `cargo clippy --manifest-path src-tauri/Cargo.toml -p codex-relay-core -p codex-relay --all-targets --all-features -- -D warnings`。
- 前端以 `npx vitest run` 传入本轮实际变更清单：现有 App、ProvidersView、CliProfilesView、AboutView、tauri service、Provider/CLI composable 与管理组件，及新增档案、发现、组卡片测试；运行 `npm run typecheck`。不为纯文案镜像实现增加无意义测试。
- 原生环境验证仅使用随机隔离注册表子键；Profile 加载/命令参数契约如需实际 CLI，仅使用隔离配置与本机回环，不能回退到真实用户目录或真实供应商。
- 若工具链/依赖实质升级、影响扩大无法圈定或形成发布候选，按验证规范升级范围；否则不启动无关全量。
- 记录命令、输入范围、退出码、数量与日志位置，相关输入未变的通过证据复用。正常失败、未知恢复和未验证项不能隐去。

## 风险文件与回滚点

- 私有存储、config/auth、动态 Profile 所有权清单、TransactionService、环境存储和文件监控：先做迁移与协调行为测试，再接 UI。
- 存储格式升级在显式事务中备份；已支持历史格式及原字节恢复保留。
- 环境旧值不落普通文件，崩溃未知不承诺恢复；发现外部漂移不覆盖。
- 初次生成、组重分配和共享值同步都不能覆盖未知同名文件；解除关联和卸载不自动删除用户数据。
- 官方 Profile 继承和未知模型 fallback 不能被枚举 ID 证明；只保证正确写入连接与命令，不宣称所有返回模型均可推理。

## 文档、规范与收尾

- 对照 PRD 验收逐项核验实现，按影响更新产品/架构、Provider 多凭据、CLI 环境、安全、事务、测试规范，以及 README、“关于”和相关断言；不重写历史归档。
- 提交前复核完整差异、引用和秘密边界，`git diff --check`，精确暂存本轮相关文件。
- 完成适用的子任务/父任务归档与会话记录后统一普通推送已配置上游，验证本地 HEAD 与远端一致。
- 若使用非主分支，遵循用户授权合并实际主分支，核验成果，再清理无独有提交、无在途任务和无未提交变更的已完成分支/worktree。推送失败保留本地成果并如实报告。
