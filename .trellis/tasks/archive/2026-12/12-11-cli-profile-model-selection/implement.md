# 实施计划：CLI Profile 模型展示与命令覆盖

## 实施与验证记录

- 2026-12-11，按用户已批准的范围在 `main` 完成默认模型展示、手动和显式获取候选、v7 只读迁移与命令复制。候选写入只更新磁盘偏好中的模型记录；旧 Provider 的 Key 和配置继续按既有方式读取。
- 补充回归先复现了旧 Provider 保存候选后找不到 Key、失效引用阻断读取、误填凭据可能作为模型返回、排队写入期间 Profile 被替换，以及移除或保存失败后仍能复制旧命令。修复后的测试覆盖这些路径、手动保留获取项、内置认证 Profile 的手动维护和清理旧候选。
- `npm run check` 的 Trellis 测试 8 项通过。两套 TypeScript 检查通过，根 Vitest 67 个文件 / 389 项通过，发布控制台 Vitest 17 个文件 / 107 项通过。两次运行的测试范围有重叠。
- Rust 门禁最初报告 command 测试的布尔比较断言，随后两项迁移测试仍预期写出 v6。已改为直接核对 Profile 原文并将迁移期望更新为 v7。最终 `npm run check:rust` 退出 0，依赖图、fmt、workspace Clippy 和 workspace tests 通过，共 527 项通过、3 项按定义跳过（两项显式真实 CLI 契约和一项递归全项目检查）。其中路径隔离集成测试 3/3 通过。
- 在独立 Chromium 会话访问本地 Vite 模拟预览，打开已关联 Profile、显式获取模拟候选并选择模型。900×620 与 600×520 均显示 `codex -p work-primary-prod -m gpt-5.6-sol`，页面滚动宽度分别为 900 和 600，对话框内容无横向溢出。剪贴板文本由 Vitest 单独核验。
- 新增网络测试只使用本地 HTTP 服务及明确的测试凭据。已检查本次改动中的凭据引用、Git 跟踪范围和高置信度秘密模式。

## Windows 构建产物

续接会话 `01a260ff-39e9-7233-9e8c-e427a9d34b7b`。按仓库发布门禁完成检查后，`npm run build` 退出 0。Tauri 构建了 0.7.0 Release 主程序和一个 x64 NSIS 安装包。Vite 输出第三方依赖注释和分块大小提示。使用 `Get-FileHash` 和 `Get-AuthenticodeSignature` 核对本轮生成的两个文件，两项签名状态均为 `NotSigned`。本轮验证范围为构建和产物，未在 Windows 上执行安装、升级或卸载。

| 本机文件 | 字节 | 最后写入时间 | SHA-256 |
| --- | ---: | --- | --- |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe` | 21357056 | 2026-12-11 07:58:16 +08:00 | `97DB1DF242F92849896E6015E630EF89A24F689CC75DE98D8A0F57F875796D92` |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe` | 5088197 | 2026-12-11 07:58:16 +08:00 | `9D913F9EC9A275BDE2A77E17E4F72CEDCC12464264D68DAE1582DBFF2B711E8D` |

## 文件和职责

- `src-tauri/crates/codex-relay-core/src/models/connection.rs`：模型候选 owner/来源结构、ConnectionCatalog 新字段和 ConnectionList 投影。
- `src-tauri/crates/codex-relay-core/src/models/cli_profile.rs`：有效模型 ID 与来源字段。
- `src-tauri/crates/codex-relay-core/src/services/provider_preference_service.rs`：v7、v6 迁移、候选规范化与校验。
- `src-tauri/crates/codex-relay-core/src/services/connection_store.rs`：候选 owner 与连接/地址/Key 引用的完整性校验。
- `src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs`：profile/default/unset 模型解析与来源标识。
- `src-tauri/crates/codex-relay-core/src/services/connection_service.rs` 和 `connection_service_tests.rs`：候选查询/编辑/删除、绑定内模型获取编排、源地址/Key 改变时清理与事务回归。
- `src-tauri/crates/codex-relay-core/src/infrastructure/model_http.rs`：有界 Models 请求与本地 HTTP 服务测试；在 `infrastructure/mod.rs` 注册模块。
- `src-tauri/src/commands/connection_commands.rs`、`src-tauri/src/lib.rs`：typed IPC 命令和 handler 注册。
- `src/types/connection.ts`、`src/types/cliProfile.ts`、`src/services/tauri.ts`、`src/preview/mockTauriPreview.ts`：跨 IPC 类型、调用和预览。
- `src/components/CliProfileList.vue`、`src/views/CliProfilesView.vue`、新增 `src/components/connections/CliProfileModelDialog.vue`：有效模型展示、模型候选管理和命令复制。
- `src/components/connections/CliProfileModelDialog.test.ts`、`src/views/CliProfilesView.test.ts`：模型交互和 Profile 列表回归。
- `README.md`、`src/views/AboutView.vue` / `.test.ts`、`.trellis/spec/project/product-contract.md`、`architecture.md`、`connection-cli-profiles.md`、`backend/service-boundaries.md`、`security/profile-environment-credentials.md`：同步对外说明、数据所有权和安全边界。

## 阶段 1：默认模型读投影

1. 在 `cli_profile_catalog.rs` 为 `resolve_profile` 加失败用例：Profile 自身 model 覆盖 base model；缺少 Profile model 时继承 base；两层都没有时 unset；无 Provider 但 TOML 可解析时仍显示模型；TOML 损坏或模型被脱敏时 unavailable。
2. 运行 `cargo test --manifest-path src-tauri/Cargo.toml -p codex-relay-core cli_profile_catalog`，确认新断言因字段不存在/投影缺失失败。
3. 先于 Provider 解析独立读取 `model`，添加 `model`、`model_source` 投影；不借用现有同时表示 Provider 与模型的 `inherits_default` 来推导来源；疑似秘密命中 `safe_log::redact` 时不回传原文。
4. 扩展 Rust/TS `CliProfile` DTO，并在 `CliProfileList` 卡片展示有效值、“继承默认配置”、“未设置”或“无法读取”。
5. 在 `CliProfilesView.test.ts` 验证三种来源；运行 `npx vitest run src/views/CliProfilesView.test.ts` 和 `npm run typecheck`。

## 阶段 2：候选模型数据与 v7 兼容

1. 在 `connection.rs` 为 `SavedCliModelOptions` 与 owner enum 写失败测试：tuple owner 可区分 URL/Key，profile owner 可标识未关联 Profile；手动和获取来源分别存储。
2. 为 `ConnectionCatalog.model_options` 加 `#[serde(default)]`，`ConnectionList` 投影候选 ID、来源、fetchedAt，不增加任何 Key/Token 字段。
3. 在 `provider_preference_service.rs` 新增 v6 专用只读迁移：version 6 解析为 version 7 内存结构、旧连接和 `modelGroups` 字节语义保留、新字段为空并标记 needs_upgrade；版本 7 严格校验。
4. 校验候选 ID 使用既有安全 `valid_model_id` 规则，owner 唯一，每个来源最多 10,000 个 ID，列表去重；对连接/地址 owner 验证连接和 URL ID，对 profile owner 校验 Profile 名称格式并拒绝非空 fetchedModels。ConnectionList 投影时过滤已不存在的连接/地址/Key tuple；CliProfilesView join 当前 Profile 清单后忽略已不存在的 Profile owner，不因陈旧候选阻塞只读列表。
5. 运行 `cargo test --manifest-path src-tauri/Cargo.toml -p codex-relay-core provider_preference_service` 及相应 `connection_store` 测试，覆盖 v6/v7 往返和旧快照保留。

## 阶段 3：手动维护、共享和生命周期清理

1. 先在 `connection_service_tests.rs` 增加红测：对同一 tuple 手动添加后两个已绑定 Profile 读到相同候选；不同 tuple 隔离；未绑定 Profile 仅有自己的手动列表。
2. 增加 `update_cli_profile_model_options(profileName, modelId, action, expectedFiles)` 服务和 `ConnectionList` 回读。每次在写锁内重新加载当前 owner 与指纹，所有更新经现有 ConnectionService/TransactionService 路径。
3. `save_urls` 地址值变化/条目删除清除该 URL 的 tuple；`save_keys` Key 值变化/条目删除清除该 Key 的 tuple；连接档案删除清除所有 tuple；仅重命名不清除。
4. Profile 删除清除其 Profile owner 候选；未关联 Profile 改为绑定时清除旧 Profile owner 候选，不迁移到新 Key；删除其中一个已绑定 Profile 保留可供同 tuple 其他 Profile 共用的候选。只读 ConnectionList 投影忽略 Key/Profile owner 已不存在的候选，不自动写回修复。
5. 故障/指纹冲突测试断言偏好、Profile TOML、四文件存在状态均按事务结果保持，手动 add/remove 不请求网络。

## 阶段 4：显式 Models 获取

1. 在 `model_http.rs` 先为纯请求边界写本地 TCP Mock 测试：`GET /models`、Bearer Header、无重定向、只读有界 body、兼容 `data[].id`、安全 model ID、重复 ID 去重、2 MiB/10,000 条边界、错误码安全映射。
2. 实现请求构造：连接超时 5 秒、总超时 30 秒、拒绝重定向、无代理时 `.no_proxy()`；只有输入 `useProxy=true` 且已保存 Relay 代理有效时才建立显式代理客户端。
3. 在 `ConnectionService::fetch_cli_profile_models(profileName, useProxy, expectedFiles)` 红测中验证只有当前已关联 Profile 可获取；绑定失效、Key/URL 不匹配、未关联 Profile 均不触发本地 Mock 请求。
4. 以 binding 的 `ConnectionState::resolve` 获取 tuple，并以 `binding_intact` 验证 Profile 文件、Token 或用户变量与所选 Key 一致；不通过连接管理对话框回传的明文 Key。
5. 请求成功后重新读取并比较文件指纹、绑定 tuple、连接 revision 和当前 Profile 认证匹配状态，再通过事务保存 `fetchedModels/fetchedAt`；失败保留先前手动和自动结果。
6. 测试断言 fake Key 只出现在本地服务器接收的 Authorization Header，命令 DTO、错误、日志捕获和持久化 JSON 均没有 fake Key、响应正文或敏感 Header。

## 阶段 5：Tauri 与 Vue 工作流

1. 在 `connection_commands.rs` 暴露 `update_cli_profile_model_options` 与 `fetch_cli_profile_models`，参数使用 camelCase typed DTO；`fetch` 只接收 Profile 名、useProxy 和文件基线。
2. 在 `lib.rs` 注册 handler，成功 mutation 调用现有安全刷新/托盘路径；根 crate command 测试覆盖错误码和返回 DTO。
3. 扩展 `src/types/connection.ts` 与 `tauri.ts`；更新 `mockTauriPreview.ts` 返回候选 owner 和 v7 migration 后示例，不含真实凭据。`CliProfilesView` 从 `App.vue` 接收当前 settings 中的 `networkProxy.enabled`，不在页面重新读取或复制设置状态。
4. 新建 `CliProfileModelDialog.vue`：接收当前 Profile 与候选来源，展示模型候选，允许手动 add/remove；绑定有效时才显示获取动作；用户显式确认是否使用已启用代理后发起请求。
5. 点击候选后复制 `profile.command + ' -m ' + modelId`；沿用当前默认命令复制按钮，profile 名和 model ID 均由后端允许字符限制，命令预览与 clipboard 文本必须相同。
6. `CliProfilesView.test.ts` 与新 dialog 测试覆盖：默认/继承模型显示、`-m` 命令、未关联禁用自动获取但允许手动操作、忙碌/错误、保留旧候选、关闭对话框晚响应丢弃、代理仅从当前用户选择传递。
7. 运行 `npx vitest run src/components/connections/CliProfileModelDialog.test.ts src/views/CliProfilesView.test.ts` 与 `npm run typecheck`。

## 阶段 6：规范、文档和受影响范围检查

- 更新产品契约、架构、连接档案规范、服务边界和 CLI Profile 凭据规范；写明 v7、ModelOptions owner、旧 `modelGroups` 独立保留、仅显式绑定模型请求和不泄漏秘密。
- 更新 README/About 中 CLI Profile 默认模型显示、模型候选管理、手动/自动范围、复制命令和不执行 CLI 的说明，并更新 About 断言。
- 运行受影响的 core 测试套件、CLI/Profile 与 connection workflow/path safety 直接边界测试、Tauri 根 crate command 编译/测试、相关 Vitest、`npm run typecheck`、`cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`、目标 crate Clippy 与 `git diff --check`。
- 用户要求打包，最终执行上列完整发布门禁。路径/密钥安全测试使用 `AppPaths::for_test` 和 `test-key-*-not-real`。

## 风险文件和回滚点

- v7 迁移必须对 v1—v6 原有值保持读取，v6 `modelGroups` 逐字段保留，不能把旧快照迁移成新候选。
- 更改 URL/Key 时的候选清理必须和对应连接偏好更改处在同一事务，不能留下指向已删除 ID 的 v7 owner。
- Models 请求失败或响应内容恶意/超限时不覆盖已保存候选；响应和请求错误不能泄漏 Key。
- 命令复制对 Profile 文件和网络均无副作用；fetch 只在用户显式点击后联网。
