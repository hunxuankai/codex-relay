# 技术设计：CLI Profiles 记事本打开配置与一键应用模型

## 1. 架构与接口设计

### 1.1 打开 Profile 配置文件（只读外部启动）
- **Core (`codex-relay-core`)**：
  - `CliProfileService::resolve_profile_file(&self, profile_name: &str) -> Result<PathBuf, AppError>`
    - 校验 `valid_profile_name(profile_name)` -> 失败返回 `INVALID_CLI_PROFILE_NAME`。
    - 遍历 `self.paths.codex_home.ancestors()` 检查已存在目录均非符号链接/重解析点 -> 失败返回 `UNSAFE_PROFILE_PATH`。
    - 检查 `self.paths.codex_home` 存在并规范化为 `root`（缺失返回 `CLI_PROFILE_NOT_FOUND`）。
    - 检查 `candidate = self.paths.codex_home.join(format!("{profile_name}.config.toml"))` 的 `symlink_metadata`（缺失返回 `CLI_PROFILE_NOT_FOUND`，非普通文件或链接返回 `UNSAFE_PROFILE_PATH`）。
    - `fs::canonicalize(&candidate)` 后校验 `parent() == Some(root)`、`file_name() == Some(expected_file_name)` 与 `is_file()` -> 失败返回 `UNSAFE_PROFILE_PATH`。
- **App (`src-tauri`)**：
  - `AppState::open_cli_profile_file(&self, profile_name: &str) -> Result<(), AppError>`：复用 `notepad_command(&path)` 启动 `notepad.exe`，失败返回 `OPEN_CLI_PROFILE_FILE_FAILED`。
  - `commands::cli_profile_commands::open_cli_profile_file(profile_name: String) -> CommandResult<()>`（及 `open_cli_profile_file_inner` 供命令测试调用），注册到 `src-tauri/src/lib.rs`。
- **Frontend**：
  - `src/services/tauri.ts` 新增 `openCliProfileFile(profileName: string): Promise<void>`。
  - `src/composables/useCliProfiles.ts` 新增 `openProfileFile(profileName: string)`（在 busy 时防重，错误写入 `actionError`）。
  - `src/components/CliProfileList.vue` 新增 `openFile: [name: string]` emit 与「打开配置」按钮（`v-if="profile.command"`，`:disabled="editBlocked"`）。
  - `src/views/CliProfilesView.vue` 连接 `@open-file="openProfileFile"`。

### 1.2 一键应用模型到当前 Profile 配置（事务写入）
- **Model (`codex-relay-core/src/models/connection.rs`)**：
  ```rust
  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase", deny_unknown_fields)]
  pub struct ApplyCliProfileModelInput {
      pub profile_name: String,
      pub model_id: String,
      pub expected_files: FileSetFingerprint,
  }
  ```
- **Core (`codex-relay-core/src/services/connection_service.rs`)**：
  - `ConnectionService::apply_cli_profile_model(&self, input: ApplyCliProfileModelInput) -> Result<ConnectionList, AppError>`
    1. 校验 `valid_profile_name(&input.profile_name)`（`INVALID_CLI_PROFILE_NAME`）和 `valid_model_id(&input.model_id)`（`INVALID_MODEL_ID`）。
    2. `ConnectionState::load` 核对 `input.expected_files == before.fingerprints`（不一致返回 `EXTERNAL_MODIFICATION_CONFLICT`）。
    3. `coordinated::read_profile` 读取目标字节（缺失返回 `CLI_PROFILE_NOT_FOUND`，不安全路径/链接返回 `UNSAFE_PROFILE_PATH`）。
    4. 凭据泄漏防护：若存在绑定，校验 `model_id` 不含解析出的连接 Key；解析目标 TOML 后同样校验 `model_id` 不含文件内 `model_providers.*.experimental_bearer_token`。
    5. `config_service::parse_document` 解析原 TOML（损坏 TOML 直接报错，不建备份不覆盖），以 `toml_edit` 仅设置 `doc["model"] = toml_edit::value(&input.model_id)`，生成 `replacement` 字节。
    6. 读取磁盘原始 `provider-preferences.json`（不写入内存 hydrate 投影），检查 `cli_bindings.get(&profile_name)`：
       - 若存在绑定且 `binding.profile_sha256 == Some(digest(&original))`：更新该条目的 `profile_sha256 = Some(digest(&replacement))`，并在本次事务写入更新后的 `preferences`；
       - 否则（未绑定或原本已外部漂移）：`preferences` 保持 `FileChange::Unchanged`，不伪造已匹配指纹。
    7. 经 `TransactionService::execute_coordinated_with_preflight` 执行：
       - `preflight` 在异步写锁内复核原始磁盘偏好中该 Profile 的绑定未变化；协调器同时复核四文件指纹和 `<name>.config.toml` 精确字节；
       - 协调器自动将目标 `<name>.config.toml` 及所有已绑定 Profile 纳入 `profiles.json` 备份；
       - `validator` 写后重读 `<name>.config.toml` 校验 TOML 可解析且顶层 `model == model_id`，若同步了 `profile_sha256` 则同时复核磁盘偏好中的指纹一致；
       - 任一步失败自动按原字节回滚并验证。
    8. 返回最新 `self.list()`。
- **App (`src-tauri`)**：
  - `commands::connection_commands::apply_cli_profile_model`（及 `apply_cli_profile_model_inner`）：持有 `begin_application_write()` 守卫，调用 `apply_cli_profile_model`，成功后调用 `crate::tray::after_provider_mutation(&app, "CLI Profile 默认模型已更新。", false)`，注册到 `src-tauri/src/lib.rs`。
- **Frontend**：
  - `src/types/connection.ts` 新增 `ApplyCliProfileModelInput`。
  - `src/services/tauri.ts` 新增 `applyCliProfileModel(input: ApplyCliProfileModelInput): Promise<ConnectionList>`。
  - `src/components/connections/CliProfileModelDialog.vue`：
    - 新增 `successMessage?: string | null` prop 与 `apply: [modelId: string]` emit；
    - 每个候选模型行提供「应用到配置」按钮（`size="small"`, `type="primary"`, `plain`, `:disabled="busy"`）；
    - 当 `currentModel` 变更为当前 `selectedModel` 时自动清空选中预览；
    - 弹窗顶部展示清晰的 `successMessage` 状态反馈并更新说明文案。
  - `src/views/CliProfilesView.vue`：
    - 新增 `applyModelOption(modelId: string)`，经 `connections.mutate` 调用 `relay.applyCliProfileModel`，成功后调用 `await refresh()` 同步 `inventory` 并显示弹窗内及页面成功提示；
    - 将 `totalBusy` 传入 `CliProfileModelDialog` 防止提交与刷新窗口内重复点击或提前关闭。
  - `src/preview/mockTauriPreview.ts`：补充 `open_cli_profile_file` 与 `apply_cli_profile_model` 开发态预览模拟。

## 2. 安全与风险控制

- 不向前端返回或记录绝对路径、API Key、Token 或配置文件正文。
- 所有测试使用 `tempfile` / `AppPaths::for_test` 或 Vitest typed mock，不访问真实 `%USERPROFILE%\.codex` 与 `%LOCALAPPDATA%\CodexRelay`。
- 验证范围按 `.trellis/spec/testing/verification.md` 选取最低充分范围：
  - Rust：`codex-relay-core` 受影响模块测试（`cli_profile_service`、`connection_service_tests`、`connection_reference_tests`）、`src-tauri` 命令测试与 `app_state` 测试、路径安全测试 `path_safety`、`cargo fmt --check`、`cargo clippy`（受影响 crate）。
  - Frontend：直接相关 Vitest（`CliProfileModelDialog.test.ts`、`CliProfilesView.test.ts`、`connection.test.ts`、`tauri.test.ts`）、`npm run typecheck`、`git diff --check`。
