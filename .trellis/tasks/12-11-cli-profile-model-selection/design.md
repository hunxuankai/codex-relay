# 设计：CLI Profile 模型展示与命令覆盖

## 1. 设计范围

本设计覆盖 CLI Profile 有效默认模型展示、手动模型候选管理、对已关联连接档案的显式模型列表获取、以及复制 `-m` 启动命令。模型候选是 Relay 私有提示数据，不替代 Codex 配置，不声称远端实际可用性。

- 所有 Profile 都显示有效默认模型：Profile 文件的 `model` 优先，否则继承 `config.toml` 的 `model`；来源为继承时单独标注；均未设置时显示“未设置”。
- 任意 Profile 都可手动添加和移除模型候选。未关联 Profile 只保存手动候选。
- 已关联 Profile 可由用户显式触发 `GET <base-url>/models`。仅使用当前绑定的连接档案、地址和 Key；同一绑定的候选在所有相关 Profile 间共用。
- 网络请求不在应用启动、列表刷新或 Profile 打开时自动发起。自动获取失败不删除原手动/已获取候选，不把响应正文带到前端。
- 保持“复制启动命令”原样；新增的模型选择只复制 `codex -p <name> -m <model>`，不会执行 CLI、改写 Profile 或改变默认模型。

## 2. 数据流与边界

```text
<name>.config.toml + config.toml
  → CliProfileCatalog::resolve_profile
  → CliProfile { model, modelSource }
  → list_cli_profiles
  → Profile 卡片展示有效模型和来源

provider-preferences.json v7
  → ConnectionCatalog.modelOptions
  → ConnectionService::list
  → ConnectionList.modelOptions（仅模型 ID、来源和更新时间）
  → CliProfilesView 按 Profile 绑定解析候选

Profile 卡片 → 模型候选对话框
  ├─ 手动添加/移除 → update_cli_profile_model_options → ConnectionService → TransactionService
  └─ 用户点击获取 → fetch_cli_profile_models → 校验绑定/读取私有 Key → GET /models
                                            → 候选校验/去重 → TransactionService

所选候选 → 已校验 Profile 命令 + `-m` → clipboard
```

Tauri DTO、服务边界和前端均不传递 Key 值或 Token。自动获取的 Key 只在 Rust 后端解析并短暂用于 Authorization Header。存储字段不得包含 Key、Token 或从其计算的额外指纹。

## 3. 候选归属与持久化

在 `ConnectionCatalog` 增加带 serde 默认值的 `model_options`。每条记录使用显式 owner 联合类型：

- `connectionKey { connectionId, baseUrlId, apiKeyId }`：已关联 Profile 的手动与自动候选。相同 tuple 共用一条记录。
- `profile { profileName }`：未关联 Profile 的手动候选；此 owner 的 `fetchedModels` 必须为空。

每条记录拆开保存 `manualModels`、`fetchedModels` 和可空的 `fetchedAt`。列表展示两种来源的去重并集；重新获取只替换 `fetchedModels`，保留手动项。手动添加/删除只修改 `manualModels`。自动获取成功但返回空数组时清除旧 `fetchedModels` 并更新时间；请求失败时保留旧值。每类来源最多 10,000 个安全模型 ID；自动获取还受 2 MiB HTTP 响应上限约束。`ConnectionCatalog::is_empty` 必须把 `model_options` 纳入判断，避免只有模型候选时整个 `connections` 被序列化省略。

更新连接档案时按源值失效共享候选：Base URL 地址值变化或删除时，清除其对应 tuple；Key 值变化或删除时，清除该 Key 的对应 tuple；仅改名称时保留。删除连接档案时清除其全部 tuple。删除未关联 Profile 时清除它的 Profile owner。读取/展示时忽略已不存在的连接、地址或 Key tuple 候选；Profile owner 由 `CliProfilesView` 与当前 Profile 清单 join，缺少 Profile 时不展示。正常删除事务仍主动清理，读操作不写回修复。profile 绑定改变后只展示新 owner 的候选；从 Profile owner 切到 tuple owner 时移除该 Profile owner 记录，不把旧 Key 的候选转移到新 Key；旧连接 tuple 可继续供其他 Profile 使用。

把 `provider-preferences.json` 写入版本从 v6 提升到 v7。v6 只读加载迁移到内存中的 v7 结构，新增 `model_options` 为空，`needs_upgrade=true`；只在现有显式用户事务写入 v7。保留 `connections.modelGroups` 原样，不展示、不读取、不迁移到新模型候选，也不改变其现有删除清理行为。v1—v5 既有只读兼容仍然有效，成功写入时写出 v7。

`ConnectionList` 增加不含凭据的 `modelOptions`。`CliProfile` 增加 `model`（可空）与 `modelSource`（`profile`、`default`、`unset`、`unavailable`），避免复用目前同时代表 Provider/model 继承的 `inheritsDefault` 来误标模型来源。先独立解析模型，再校验 Provider，确保缺少 Provider 的有效 TOML 仍显示模型。模型文本经过 `safe_log::redact`；疑似敏感值不回传原文，来源标记为 `unavailable`。

## 4. 自动获取和安全边界

`ConnectionService::fetch_cli_profile_models` 只接受 `profileName`、`useProxy` 和 `expectedFiles`：

1. 在共享写事务前加载最新 `ConnectionState`，校验文件指纹、Profile 存在、CLI binding 存在，且连接/地址/Key ID 仍可解析。
2. 读取 Profile 配置并通过 `connection_state::binding_intact` 核对 Profile 文件指纹、真实认证模式和凭据；`envKey` 还需确认用户变量匹配、同名系统变量不存在。地址来自绑定的稳定 URL ID。任一不匹配时返回冲突，不发请求。
3. 默认直连。只有用户在本次对话框明确勾选代理，且 Relay 的网络代理已启用时，使用已保存的代理设置；前端不提交代理 URL。
4. 用无重定向 HTTP 客户端请求该绑定 URL 下的 `/models`，Bearer Key 只进入 Authorization Header。延续移除前模型请求的安全边界：连接超时 5 秒、总超时 30 秒、响应上限 2 MiB、模型 ID 上限 10,000 项，排序去重。
5. 仅接受 `data: [{ id: string }]` 形式。每个 ID 使用 Profile 创建模型同一安全校验（1–240 ASCII 字节、允许的 ASCII 集合、不能以 `-` 开头、不能命中脱敏器）；响应模型含当前 Key 或疑似敏感值时整次拒绝。
6. 网络期间结束后重新检查文件指纹、绑定 tuple、连接 revision，并再次调用 `binding_intact` 核对当前 Profile 和 `envKey` 用户变量；任何来源改变都不保存旧响应。
7. 只把白名单错误映射为稳定安全消息；不返回或记录请求/响应正文、Authorization、Key、完整 URL 查询或网络错误原文。

无绑定、绑定失效、Profile 配置与绑定不一致、认证缺失/不支持、401/403、404、429、响应格式错误和超限均显示可操作的安全提示。自动获取失败不能清除候选；用户仍可手动维护。

`update_cli_profile_model_options` 接受 `profileName`、`modelId`、`action`（add/remove）及 `expectedFiles`。服务按当前 binding 解析 owner，复核模型 ID，读入 v7 规范化偏好后执行原子事务。两个命令都不能改写 Profile TOML、连接 Key 或用户环境变量；以 `expectedFiles` 防止旧候选覆盖并发偏好修改。

## 5. UI 交互

- Profile 卡片在身份区域展示 `当前模型：<id>`；继承时显示“继承默认配置”，未设置时显示“未设置”。
- 保留当前默认命令预览和“复制启动命令”按钮。
- 增加“模型命令”入口，打开单 Profile 对话框。对话框列出当前 owner 的模型候选；选择模型后可预览并复制 `profile.command + ' -m ' + modelId`。
- 对话框提供手动添加模型 ID、移除手动候选、复制当前候选。来源标记区分“手动”和“获取”；同一 ID 同时存在两种来源时合并展示。过滤与 Profile 有效默认模型相同的候选，但保留共享存储记录以供其他 Profile 使用。
- 当前 Profile 已关联且绑定可用时提供“获取模型列表”按钮。每次请求都由用户点击。仅当 Relay 代理启用时显示可选代理勾选框，默认关闭；未关联 Profile 隐藏自动获取，保留手动操作。
- 读取/写入使用 `useConnections` 的 loading/busy/error 和文件指纹；fetch 期间禁用重复操作；晚响应不得覆盖已切换 Profile 或已关闭对话框的状态。新鲜候选来自 `ConnectionList.modelOptions`，页面刷新会读同一持久化事实。
- 模型 ID 采用 Element Plus 表单组件和项目既有模型 ID 校验，不使用 HTML 注入或手工拼接 API payload。

## 6. 文件职责

| 文件 | 职责 |
|---|---|
| `src-tauri/crates/codex-relay-core/src/models/connection.rs` | 候选 owner、来源、偏好 DTO 与 `ConnectionList.modelOptions` |
| `src-tauri/crates/codex-relay-core/src/models/cli_profile.rs` | CLI Profile 有效模型和来源字段 |
| `src-tauri/crates/codex-relay-core/src/services/provider_preference_service.rs` | v7 读写、v6 只读迁移、候选和 owner 验证 |
| `src-tauri/crates/codex-relay-core/src/services/connection_service.rs` | tuple 查询、手动候选事务、连接值变化时候选清理、按绑定 fetch orchestration |
| `src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs` | 解析 profile/default/unset 模型来源，保留安全投影 |
| `src-tauri/crates/codex-relay-core/src/infrastructure/model_http.rs` | 有界 `/models` GET、无重定向、代理选择、脱敏错误和 model ID 校验 |
| `src-tauri/src/commands/connection_commands.rs`、`src-tauri/src/lib.rs` | 注册/映射两个 typed commands，成功后触发安全刷新 |
| `src/types/connection.ts`、`src/types/cliProfile.ts`、`src/services/tauri.ts`、`src/preview/mockTauriPreview.ts` | TS DTO、唯一 IPC 包装边界和开发预览数据 |
| `src/components/CliProfileList.vue`、`src/views/CliProfilesView.vue` | 显示有效默认模型、保留原命令复制、连接模型状态与 Profile 选择关联 |
| `src/components/connections/CliProfileModelDialog.vue` | 手动模型管理、获取、候选选择和命令复制 |
| `src/components/connections/CliProfileModelDialog.test.ts`、`src/views/CliProfilesView.test.ts` | 用户可见交互、DTO 与命令复制边界 |
| `src-tauri/crates/codex-relay-core/src/services/provider_preference_service.rs`、`connection_service_tests.rs`、`cli_profile_catalog.rs` tests | 迁移、共享、失效、配置投影和临时存储回归 |
| `.trellis/spec/project/product-contract.md`、`architecture.md`、`connection-cli-profiles.md`、`backend/service-boundaries.md`、`security/profile-environment-credentials.md`、`src/views/AboutView.vue` 与其测试、`README.md` | 同步产品契约、数据所有权、安全和用户文档 |

## 7. 主要权衡

- 模型候选保存在既有 `provider-preferences.json`，与 Profile/连接所有权一致，避免新增一个需加入路径、备份、监控和恢复矩阵的文件；代价是需要 v7 迁移和旧版本兼容测试。
- 管理的 Key 按完整引用 tuple 共享；未关联 Profile 只能手动录入并按 Profile 名称保存，避免扫描或访问无法确认归属的外部认证。
- 复制其他模型时用命令行单次覆盖，不把选择写入 `.config.toml`，保持模型选择为一次启动的临时动作。
- 远程模型列表只能说明服务返回了候选 ID，不能证明 Codex CLI 当前版本或真实回合支持；UI 应称“候选模型”，保留用户显式刷新。

## 8. 验证范围

- `CliProfileCatalog` 临时文件测试：Profile 覆盖 base、继承 base、两处未设置、无效 TOML/危险模型内容。
- 私有偏好：v6 → v7 只读迁移、`modelGroups` 原样往返、候选 add/remove/去重/owner 验证与 tuple 共享。
- `ConnectionService` 临时目录：相同 tuple 的两个 Profile 读取相同候选；不同 Key/地址隔离；改 URL/Key 或删除源时清除关联候选；失败/过期指纹不写文件且 Profile/环境保持原样。
- HTTP：本地 Mock 验证路径、Bearer 使用、可选代理、无重定向、超时、401/403、404、429、JSON shape、响应上限、ID 校验、Key 回显拒绝；输出不含 fake key 或响应正文。
- 前端：有效模型及继承标签、默认命令仍不带 `-m`、候选选择复制带 `-m`、手动 add/remove、自动获取仅关联 Profile 有入口、未关联只显示手动操作、失败后保留原候选、取消/晚响应不覆盖新状态。
- 按 `.trellis/spec/testing/verification.md` 运行受影响的 core/Rust workflow 测试、Tauri command 编译、相关 Vitest 与 `npm run typecheck`，并完成路径/秘密、`git diff --check` 和文档断言核对；除非触发全量条件，不运行全仓测试。
