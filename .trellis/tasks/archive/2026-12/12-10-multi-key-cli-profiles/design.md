# 技术设计：多 Key 并行 CLI Profiles 批量创建、删除与模型分组按 Key 展开

## 1. 架构与跨层数据流

```text
ConnectionsView ──(@create-cli-profiles)──▶ App.vue ──(initialCreateConnectionId)──▶ CliProfilesView
                                                                                       │
                      ┌────────────────────────────────────────────────────────────────┴───────────────────────────────┐
                      ▼                                                                                                ▼
        已配置 Profiles 页签                                                                            模型发现与批量分组页签
  ├─ CliProfileCreateDialog (ElDialog) ──▶ create_cli_profiles ──▶ ConnectionService::create_cli_profiles     ModelDiscoveryPanel
  ├─ CliProfileList (新增删除按钮)                                      │                                        └─ ModelGroupCard (支持单条/多 Key 展开)
  └─ ConfirmDialog (删除二次确认) ───────▶ delete_cli_profile  ──▶ ConnectionService::delete_cli_profile              │
                                                                        │                                             ▼
                                                                        ▼                                   prepare_cli_model_groups
                                                       TransactionService::execute_coordinated              apply_cli_model_groups
                                                       (锁/四文件指纹/profiles.json 备份/原子写删/回滚)            └─ GroupLaunchService (按 (groupId, keyId) 去重)
```

## 2. 后端设计（`codex-relay-core` & `src-tauri`）

### 2.1 新增模型 DTO（`models/connection.rs`）

```rust
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateCliProfileEntry {
    pub profile_name: String,
    pub api_key_id: String,
    #[serde(default)]
    pub auth_mode: Option<ProfileAuthMode>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub overwrite_existing: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateCliProfilesInput {
    pub connection_id: String,
    pub base_url_id: String,
    pub entries: Vec<CreateCliProfileEntry>,
    pub expected_files: FileSetFingerprint,
}
```

### 2.2 批量创建 `ConnectionService::create_cli_profiles`

1. 加载 `before = ConnectionState::load(paths)?`，校验 `expected_files == before.fingerprints`（否则返回 `EXTERNAL_MODIFICATION_CONFLICT`）。
2. 校验 `entries` 非空且不超过 64 条；校验连接档案和 `base_url_id` 存在。
3. 读取 `catalog = CliProfileCatalog::read(paths)?` 用于识别磁盘上已存在的 Profile（含大小写对比）。
4. 逐条校验：
   - `valid_profile_name(&entry.profile_name)`；
   - `entry.model`（若非空）必须通过 `valid_model_id`；
   - 批内 `profile_name.to_ascii_lowercase()` 唯一（否则返回 `CLI_PROFILE_NAME_CONFLICT`）；
   - `api_key_id` 在所选连接档案中存在；
   - 读取 `existing = read_profile(paths, &entry.profile_name)?`：
     - 若存在同名受管绑定但仅大小写不同（`cli_bindings` 中有 `eq_ignore_ascii_case` 但不相等的 key），返回 `CLI_PROFILE_NAME_CONFLICT`；
     - 若磁盘目录存在仅大小写不同的 Profile（`catalog.profiles` 中有 `eq_ignore_ascii_case` 但不相等），返回 `CLI_PROFILE_NAME_CONFLICT`；
     - 若 `existing.is_some()`：
       - 若 `!entry.overwrite_existing`，返回 `CLI_PROFILE_NAME_CONFLICT`；
       - 若已在 `cli_bindings` 中，保留原 `profile_sha256`（由 `persist` 校验文件未被外部篡改）及同 `auth_mode` 时的 `variable`；
       - 若未在 `cli_bindings` 中（未受管文件且用户显式勾选 `overwrite_existing`），将其视作显式接管（与 `bind_cli` 一致，用 `toml_edit` 在原文上创建隔离 `relay-*` 路由并备份原字节）。
     - 若 `existing.is_none()`：按全新 Profile 创建（即使存在指向已删文件的悬空旧绑定也忽略并重建，复用 `recreating_missing` 语义）。
5. 为 `connection_state::persist` 新增参数 `explicit_models: &BTreeMap<String, String>`：当 `entry.model` 存在时传入，由 `render_profile` 写入顶层 `model`；缺省时不覆盖已有 `model` 也不写入空值。
6. 调用 `self.commit_with_models(&before, next, input.expected_files, &created_names, None, &explicit_models).await`。

### 2.3 删除 `ConnectionService::delete_cli_profile`

1. 校验 `valid_profile_name(profile_name)`（否则 `UNSAFE_PROFILE_PATH`）。
2. 加载 `before = ConnectionState::load(paths)?`，校验 `expected_files == before.fingerprints`（否则 `EXTERNAL_MODIFICATION_CONFLICT`）。
3. 读取 `original = read_profile(paths, profile_name)?`（自动拦截 symlink/reparse point 与超限文件）。
4. 若磁盘文件不存在且 `cli_bindings` 与 `model_groups` 均不含该名称，返回 `CLI_PROFILE_NOT_FOUND`。
5. 构造 `next`：移除 `next.preferences.connections.cli_bindings.remove(profile_name)` 与 `next.preferences.connections.model_groups.remove(profile_name)`。
6. 构造 `CoordinatedRequest`：
   - `files`：`preferences` 写入更新后的 `next.preferences`，其余 `Unchanged`；
   - `profiles`：若 `original.is_some()`，加入 `ProfileFileChange { name: profile_name, expected: original, replacement: None }`；
   - `environment`：空（不自动删除 Windows 用户环境变量，保持与既有契约一致）。
7. 经 `TransactionService::execute_coordinated` 执行：
   - 事务备份将 `profile_name` 纳入 `profiles.json`（含原文件精确字节），`metadata.profilesExisted = true`；
   - 原子删除 `<profile_name>.config.toml` 并更新 `provider-preferences.json`；
   - 写后校验确认 `read_profile(paths, profile_name)? == None`；
   - 失败时按事务开始状态回滚（精确写回原文件字节与原偏好）。
8. 返回更新后的 `ConnectionList`。

### 2.4 模型分组多 Key 展开（`GroupLaunchService::prepare`）

- 将 `let mut groups = BTreeSet::new()` 改为 `let mut group_keys = BTreeSet::new()`：
  - 检查 `!group_keys.insert((&choice.group_id, &choice.key_id))`；
  - 仍保留 `names.insert(choice.profile_name.to_ascii_lowercase())`、`group.key_ids.contains(&choice.key_id)`、`group.models.contains(&choice.model)` 以及文件所有权与外部修改校验。
- `apply()`、`saved()`、`command()` 本身按 `profile_name` 索引，天然支持同组多 Key 生成多个独立 Profile。

### 2.5 Tauri IPC 命令（`src-tauri/src/commands/connection_commands.rs` & `lib.rs`）

- 新增 `create_cli_profiles(app, state, input: CreateCliProfilesInput) -> Result<CommandResult<ConnectionList>, InvokeError>`
- 新增 `delete_cli_profile(app, state, profile_name: String, expected_files: FileSetFingerprint) -> Result<CommandResult<ConnectionList>, InvokeError>`
- 均获取 `state.begin_application_write()`，成功后调用 `crate::tray::after_provider_mutation(...)` 通知刷新。

## 3. 前端设计

### 3.1 IPC 与类型层
- `src/types/connection.ts`：新增 `CreateCliProfileEntry`、`CreateCliProfilesInput`。
- `src/services/tauri.ts`：新增 `createCliProfiles`、`deleteCliProfile`。
- `src/preview/mockTauriPreview.ts`：实现对应 mock 逻辑。

### 3.2 新增弹窗组件 `src/components/connections/CliProfileCreateDialog.vue`
- 使用 `ElDialog`（`close-on-click-modal="false"`、busy 时禁止关闭、`destroy-on-close`、关闭后恢复焦点）。
- 接收 props：`open`, `profiles`（连接档案列表）, `cliBindings`, `existingProfileNames`, `initialConnectionId`, `busy`, `errorMessage`。
- 内置名称规范化助手 `suggestCliProfileName(connectionSlug, keyName, index, usedNames)`：
  - 将 ASCII 字母/数字/`-`/`_` 提取为可读 slug，中文或空 slug 回退为 `key-<n>` / `<connectionId>-k<n>`，保证全部合法且批内唯一。
- 交互流程：
  1. 选择连接档案（若只有一个地址自动预选 Base URL）；
  2. 选择认证方式（默认 `bearerToken`，复用 `ProfileAuthModeSelect`）与可选默认模型输入框；
  3. Key 列表（带全选/反选与已选数量）：每行包含勾选框、Key 名称、Profile 名称输入、`codex -p <name>` 预览、状态标签；
  4. 名称状态判定：
     - `empty` / `invalid` / `duplicate`（批内忽略大小写重名）→ 阻断；
     - `caseMismatch`（与已有 Profile 仅大小写不同）→ 显示原名并提供一键「改用原名称」按钮；
     - `existingManaged` / `existingUnmanaged`（磁盘已有同名 Profile）→ 默认阻断，展示本行「确认覆盖已有 Profile「xxx」」复选框，勾选后放行并提示写入前自动备份；
     - `new` → 直接可创建。
  5. 表单提交 `submit` 内部显式检查 `busy` 和所有校验条件，emit `{ connectionId, baseUrlId, entries }`。

### 3.3 `CliProfileList.vue` 与 `CliProfilesView.vue`
- `CliProfileList.vue`：每张卡片增加 `删除` 按钮（`type="danger" plain size="small"`，emit `delete: [name: string]`）。
- `CliProfilesView.vue`：
  - 接收可选 prop `initialCreateConnectionId?: string | null` 与 emit `consumedCreateConnection`；
  - 头部新增主按钮「新建 CLI Profiles」；空状态新增「从连接档案批量新建 Profile」按钮；
  - 挂载 `CliProfileCreateDialog` 和删除用的 `ConfirmDialog`；
  - 创建/删除成功后同时刷新 `inventory` 与 `connections`，展示清晰成功提示（含已生成的 `codex -p xxx` 摘要）。

### 3.4 `ConnectionsView.vue` 与 `App.vue`
- `ConnectionsView.vue`：档案卡片操作区新增「创建 CLI Profiles」按钮，emit `createCliProfiles: [connectionId: string]`。
- `App.vue`：响应 `ConnectionsView` 的 `@create-cli-profiles`，保存 `pendingCliProfileConnectionId` 并切换至 `profiles` 视图；`CliProfilesView` 消费后通知清除。

### 3.5 `ModelGroupCard.vue` 与 `ModelDiscoveryPanel.vue`
- `ModelDiscoveryPanel.vue`：`drafts` 升级为 `Record<string, ModelGroupChoice[]>`（每个 group 默认 1 条草稿，保持单选兼容）。
- `ModelGroupCard.vue`：支持传入 `drafts: readonly ModelGroupChoice[]` 与 `nameStatuses: readonly ProfileNameStatus[]`：
  - 单条模式保留全部既有文案与 `aria-label`；
  - 当 `keys.length > 1` 时，卡片头部提供「按 Key 拆分并行（N 把）」/「收起为单 Profile」与「+ 添加 Key」按钮，多条模式下每行可独立改名、选 Key（禁用同组已选 Key）、选模型、选认证方式、确认覆盖或移除该行；
  - 同步检查批内跨组/组内重名与组内重复 Key。

## 4. 验证策略

按 `.trellis/spec/testing/verification.md` 选择最低充分范围：
- Rust core：`cargo test -p codex-relay-core`（覆盖 `connection_service_tests`、`group_launch_tests`、`connection_workflow`、`path_safety` 等）；
- Tauri crate：`cargo test --manifest-path src-tauri/Cargo.toml --lib commands` + `cargo clippy --workspace --all-targets -- -D warnings`；
- 前端：受影响的 Vitest 套件（`CliProfilesView.test.ts`、`CliProfileCreateDialog.test.ts`、`ModelDiscoveryPanel.test.ts`、`ConnectionsView.test.ts`、`App.test.ts` 等）+ `npm run typecheck`；
- 最终检查 `git diff --check` 与安全/密钥/路径边界核对。
