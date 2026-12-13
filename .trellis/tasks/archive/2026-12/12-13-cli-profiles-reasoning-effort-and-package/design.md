# 技术设计：CLI Profiles 显示与更改当前等级并打包

## 1. 后端设计（`codex-relay-core` + `src-tauri`）

### 1.1 读取与投影（`cli_profile_catalog.rs` / `cli_profile_service.rs` / `models/cli_profile.rs`）
- 在 `codex-relay-core/src/services/cli_profile_catalog.rs` 定义：
  - `pub const CLI_PROFILE_REASONING_EFFORTS: &[&str] = &["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"];`
  - `pub(crate) fn valid_cli_reasoning_effort(effort: &str) -> bool`：严格匹配 `CLI_PROFILE_REASONING_EFFORTS` 小写白名单。
  - `pub(crate) fn reasoning_effort_options_for_model(model: Option<&str>) -> Vec<String>`：优先匹配 `provider_preference_service::model_catalog()` 对应模型的 `reasoning_efforts`；否则回退 `CLI_PROFILE_REASONING_EFFORTS`。
  - `resolve_reasoning_effort(settings: &Layers<'_>) -> (Option<String>, ProfileModelSource)`：按 Profile 顶层 → 全局 `config.toml` 顶层解析 `model_reasoning_effort`；非字符串、空白或 `redact(value) != value` 返回 `(None, ProfileModelSource::Unavailable)`。
  - `ProfileConfig` 新增 `reasoning_effort: Option<String>` 与 `reasoning_effort_source: ProfileModelSource`，`inherits_default` 同步纳入 `model_reasoning_effort` 继承状态。
- 在 `codex-relay-core/src/services/cli_profile_service.rs`：
  - `display_reasoning_effort(profile, user_key)` 复用与 `display_model` 相同的密钥泄漏防护（检测 bearer token 与用户变量值），防止敏感字符串通过 `model_reasoning_effort` 字段外泄。
  - `CliProfile` 新增字段（camelCase 序列化）：
    - `reasoning_effort: Option<String>`
    - `reasoning_effort_source: ProfileModelSource`
    - `reasoning_effort_options: Vec<String>`（由有效 `model` 经 `reasoning_effort_options_for_model` 派生）。

### 1.2 事务写入（`models/connection.rs` / `connection_service.rs`）
- 新增输入 DTO：
  ```rust
  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase", deny_unknown_fields)]
  pub struct ApplyCliProfileReasoningEffortInput {
      pub profile_name: String,
      #[serde(default)]
      pub reasoning_effort: Option<String>,
      pub expected_files: FileSetFingerprint,
  }
  ```
- `ConnectionService::apply_cli_profile_reasoning_effort(&self, input: ApplyCliProfileReasoningEffortInput) -> Result<ConnectionList, AppError>`：
  1. 校验 `valid_profile_name(&input.profile_name)`（`INVALID_CLI_PROFILE_NAME`）。
  2. 若 `input.reasoning_effort` 为 `Some(ref effort)`，校验 `valid_cli_reasoning_effort(effort)`，失败返回 `INVALID_MODEL_REASONING_EFFORT`。
  3. 复用与 `apply_cli_profile_model` 相同的安全 Profile 顶层写入流程：
     - `ConnectionState::load` 核对 `input.expected_files == before.fingerprints`（不一致返回 `EXTERNAL_MODIFICATION_CONFLICT`）。
     - `coordinated::read_profile` 读取目标字节（缺失返回 `CLI_PROFILE_NOT_FOUND`，符号链接/重解析点等返回 `UNSAFE_PROFILE_PATH`）。
     - UTF-8 与 `config_service::parse_document` 解析（损坏 TOML 返回 `INVALID_CONFIG_TOML`，不写入、不建备份）。
     - `toml_edit` 局部修改：
       - `Some(effort)`：使用保留格式/注释的顶层键值更新设置 `model_reasoning_effort = "<effort>"`；
       - `None`：`doc.remove("model_reasoning_effort")` 清除独立等级以继承全局默认配置。
     - 仅从磁盘原始 `provider-preferences.json` 读取基线（不落盘内存补全的旧 Provider 投影）：
       - 若存在 `cli_bindings[name]` 且写入前 `profile_sha256 == Some(digest(&original))`，同事务更新为 `Some(digest(&replacement))`；
       - 否则保持 `preferences` `FileChange::Unchanged`，不掩盖外部漂移。
     - 经 `TransactionService::execute_coordinated_with_preflight` 执行（动态备份目标与全部已绑定 Profile、写锁内复核原始绑定未变化、写后重读 TOML 校验顶层 `model_reasoning_effort == expected` 及同步后的 `profile_sha256`）。
  4. 返回最新 `self.list()`。

### 1.3 Tauri Command（`src-tauri/src/commands/connection_commands.rs` / `src-tauri/src/lib.rs`）
- 新增 `apply_cli_profile_reasoning_effort_inner` 与 `#[tauri::command] pub async fn apply_cli_profile_reasoning_effort`，持有 `state.begin_application_write()` 守卫，成功后调用 `crate::tray::after_provider_mutation(&app, "CLI Profile 推理等级已更新。", false)`。
- 在 `src-tauri/src/lib.rs` 的 `tauri::generate_handler!` 中注册该命令。

## 2. 前端设计（`src/`）

- `src/types/cliProfile.ts`：`CliProfile` 新增 `reasoningEffort: string | null`、`reasoningEffortSource: ProfileModelSource`、`reasoningEffortOptions: readonly string[]`。
- `src/types/connection.ts`：新增 `ApplyCliProfileReasoningEffortInput`。
- `src/services/tauri.ts`：新增 `applyCliProfileReasoningEffort(input)`。
- `src/preview/mockTauriPreview.ts`：补全 mock `CliProfile` 等级字段与 `apply_cli_profile_reasoning_effort` 处理。
- `src/components/CliProfileList.vue`：
  - 元数据栏在当前模型后括号显示当前等级：`当前模型：<code>{{ profile.model }}</code> ({{ effortText }})`；当 `reasoningEffortSource === 'default'` 时补充「等级继承默认配置」标签；模型未设置或不可用时同样合理展示等级状态。
  - 操作栏（`v-if="profile.command"`）新增紧凑 `ElSelect`（`size="small"`，最小高度 32px，前缀「等级」，`:aria-label="'更改 ' + profile.name + ' 的当前等级'"`，`:disabled="editBlocked"`），列出该 Profile 的可选等级（含已存在但不在目录内的当前安全值），并在 `reasoningEffortSource === 'profile'` 时提供「恢复继承默认」项；变更时 emit `changeReasoningEffort(profile.name, effortOrNull)`。
- `src/components/connections/CliProfileModelDialog.vue`：
  - 新增 `currentReasoningEffort?: string | null`、`reasoningEffortSource?: ProfileModelSource`、`reasoningEffortOptions?: readonly string[]` props 与 `applyEffort: [reasoningEffort: string | null]` emit。
  - 顶部当前默认模型后括号显示当前等级，下方提供 `ElSegmented` 推理等级切换控件（与全局 `ProviderPreferenceControls` 保持一致体验）及 `reasoningEffortSource === 'profile'` 时的「继承默认」按钮。
- `src/views/CliProfilesView.vue`：
  - 筛选索引纳入 `profile.reasoningEffort`。
  - 新增 `applyReasoningEffort(profileName, reasoningEffort)`，经 `connections.mutate` 调用 `relay.applyCliProfileReasoningEffort`，成功后 `await refresh()` 并展示清晰反馈（同步更新模型对话框内提示）。

## 3. 安全与验证边界

- 绝不向前端或日志暴露绝对路径、API Key、Token 或原始配置文件内容。
- 所有自动化测试使用 `tempfile` / `AppPaths::for_test` 与 Vitest typed mock，不访问真实 `.codex` 与 `%LOCALAPPDATA%\CodexRelay`。
- 开发阶段执行针对性 Rust/Vitest/typecheck 测试；打包前运行完整 `npm run check`，随后执行 `npm run build` 并核对 `CodexRelay.exe` 与 NSIS 安装包实际元数据。
