# 设计方案：CLI Profiles 排序

## 1. 数据模型与持久化

### `provider-preferences.json`（保持 v7）
在 `ProviderPreferenceStore` 中新增两个与 `providerOrder` 平级的可选字段：
```rust
#[serde(default, rename = "cliProfileOrder", skip_serializing_if = "Vec::is_empty")]
pub cli_profile_order: Vec<String>,
#[serde(default, rename = "cliProfileGroupOrder", skip_serializing_if = "Vec::is_empty")]
pub cli_profile_group_order: Vec<String>,
```
- 历史 v1–v6 与既有 v7 文件缺省反序列化为空数组，无须升版。
- `normalize_store` 校验：
  - `cli_profile_order`：每项须通过 `valid_profile_name`，且按 ASCII 忽略大小写去重。
  - `cli_profile_group_order`：每项须为 `"unlinked"`、`"unavailable"` 或 `"connection:<id>"`（其中 `<id>` 经 `validate_provider_id` 规范化一致），且不允许重复。

### 事务操作类型
- `TransactionOperation::ReorderCliProfiles`（序列化与备份目录操作名 `"reorder_cli_profiles"`）。
- `src/utils/formatters.ts` 补充 `reorder_cli_profiles: '调整 CLI Profiles 顺序'`。

## 2. Rust Core 与 IPC 契约

### DTO（`models/cli_profile.rs` & `src/types/cliProfile.ts`）
- `CliProfileList` 增加：
  - `group_order: Vec<String>`（`groupOrder`）
  - `fingerprints: FileSetFingerprint`（`fingerprints`）
- 新增 `ReorderCliProfilesInput`（`#[serde(rename_all = "camelCase", deny_unknown_fields)]`）：
  ```rust
  pub struct ReorderCliProfilesInput {
      #[serde(default)]
      pub profile_names: Option<Vec<String>>,
      #[serde(default)]
      pub group_order: Option<Vec<String>>,
      pub expected_files: FileSetFingerprint,
  }
  ```

### 服务层（`CliProfileService`）
- `list(&self) -> Result<CliProfileList, AppError>`：
  - 读取 `CliProfileCatalog`、`ProviderPreferenceService::load()` 与 `connection_state::fingerprints(&self.paths)`。
  - 使用 `ordered_cli_profiles(&preferences.cli_profile_order, &catalog.profiles)` 对有效 Profile 按已保存顺序排列，未在列表中的新 Profile 按既有字母序追加在后。
  - 返回 `group_order: preferences.cli_profile_group_order` 与 `fingerprints`。
- `reorder(&self, input: ReorderCliProfilesInput) -> Result<CliProfileList, AppError>`：
  - 至少提供 `profile_names` 或 `group_order` 之一，否则返回 `INVALID_CLI_PROFILE_ORDER`。
  - 直接从磁盘读取 `ProviderPreferenceService::load()`（绝不经 `connection_store::hydrate` 落盘内存补全的旧 Provider）。
  - 校验 `profile_names` 须为当前磁盘上所有可排序 Profile（`command.is_some()`）的精确排列。
  - 校验 `group_order` 须为当前磁盘上所有活动分组 ID（根据 `CliProfileCatalog` 与磁盘 `connections` 推导的 `connection:<id>` / `unavailable` / `unlinked`）的精确排列。
  - 经 `TransactionService::execute_coordinated_with_preflight`：
    - `operation = TransactionOperation::ReorderCliProfiles`
    - 携带 `expected_files` 指纹校验与动态 `profiles.json` 备份保护
    - `preflight` 持写锁内复核当前磁盘可排序 Profile 集合与活动分组集合未变化
    - 仅更新 `provider-preferences.json`
    - 写后验证重读 `provider-preferences.json` 确认 `cli_profile_order` 与 `cli_profile_group_order` 精确落盘
  - 返回刷新后的 `self.list()`。

### 删除清理
- `ConnectionService::delete_cli_profile`：从 `cli_profile_order` 移除被删 Profile 名（并将 `had_order` 纳入写回判断）。
- `ConnectionService::delete` 与 `ProviderService::delete_provider`：从 `cli_profile_group_order` 移除 `connection:<id>`。

### Tauri Command（`cli_profile_commands.rs`）
- 新增 `reorder_cli_profiles_inner` 与 `#[tauri::command] pub async fn reorder_cli_profiles(app, state, input)`：
  - 使用 `state.begin_application_write()` 与 `guard.finish(result.success)` 避免误报外部修改基线漂移。
  - 成功后调用 `crate::tray::after_provider_mutation(&app, "CLI Profiles 顺序已保存。", false)`，确保 `useConnections` 同步最新指纹。
- 在 `src-tauri/src/lib.rs` 注册 `commands::cli_profile_commands::reorder_cli_profiles`。

## 3. 前端交互与状态管理

- `src/services/tauri.ts`：新增 `reorderCliProfiles(input: ReorderCliProfilesInput): Promise<CliProfileList>`。
- `src/composables/useCliProfiles.ts`：
  - 新增 `reorderProfiles(profileNames: readonly string[])` 与 `reorderGroups(groupOrder: readonly string[])`。
  - 校验完整性、记录快照、乐观更新 `inventory.value`（`profiles` 或 `groupOrder`），调用 `relay.reorderCliProfiles(...)`，成功直接采用返回的 `CliProfileList` 并显示成功提示；失败自动恢复原顺序并显示安全错误提示。
- `src/views/CliProfilesView.vue`：
  - 计算 `profileGroups` 时按 `inventory.value?.groupOrder` 排列已有分组，未在列表中的分组按默认顺序追加（连接档案分组 → 不可用 → 未关联）。
  - 传入 `:reorder-disabled="totalBusy || Boolean(readError) || Boolean(normalizedQuery)"` 和 `:filtering="Boolean(normalizedQuery)"`。
  - 响应 `@reorder-profiles`：根据目标分组内的新顺序重排全量可排序 Profile 名称数组，调用 `reorderProfiles(nextNames)`。
  - 响应 `@reorder-groups`：调用 `reorderGroups(nextGroupIds)`。
- `src/components/CliProfileList.vue`：
  - 组头与 Profile 卡片左侧各自提供与 `ProviderList.vue` 视觉一致的 `⠿` 拖拽手柄按钮（`ElButton text size="small"`，36px 宽，支持 HTML5 拖拽与 `↑/↓` 键盘排序，附带 `aria-label`、`title` 与 `aria-live="polite"` 播报）。
  - 严格隔离分组拖拽与组内 Profile 拖拽事件（Profile 拖拽调用 `stopPropagation()` 且仅接受同组目标，分组拖拽忽略内层处理直接冒泡到分组 `<li>`）。
  - 遵循 Vue / Element Plus 规范：不在裸按钮类上覆写静态颜色，仅控制布局；保持暗色/浅色与窄屏兼容。
- `src/preview/mockTauriPreview.ts`：补充 `groupOrder`、`fingerprints` 与 `reorder_cli_profiles` mock 处理。
