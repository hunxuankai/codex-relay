# 技术设计：自检详细信息与外部修改基线修复

## 1. 架构概览与模块边界

改动跨越三个清晰边界，遵循现有 `codex-relay-core` → `src-tauri` → Vue 前端的单向 DTO 契约：

1. **共享模型层（`src-tauri/crates/codex-relay-core`）**：
   - `models/health.rs`：扩展 `HealthCheck`，新增 `HealthCheckActionKind` 与 `HealthCheckAction` 类型化枚举/结构体。
   - `services/config_service.rs`：新增只读辅助函数 `parse_document_error_line(source: &str) -> Option<usize>`，从 `toml_edit::TomlError::span()` 计算 1-based 行号，不返回任何配置原文文本。
2. **桌面后端层（`src-tauri/src`）**：
   - `services/self_check_service.rs`：
     - 为所有检查项生成结构化 `details`、`suggestion`、`actions`。
     - 改进 `baseline` 生命周期：`run_critical_checks()` 仅在 `baseline.is_none()` 时初始化基线；新增 `sync_baseline_for_application_write(before, after)`（按受管文件增量同步）与 `sync_baseline_full()`（用于备份恢复及用户显式确认）；新增 `acknowledge_external_modification().await -> Result<HealthReport, AppError>`。
     - 外部修改对比改为基于 `(exists, sha256)` 逐文件比对四份受管文件，输出无长度侧信道、无内容的变更明细。
   - `app_state.rs`：将 `begin_application_write()` 返回值升级为 `ManagedWriteGuard`，在获取文件监控 `ApplicationWriteGuard` 的同时记录写前 `FileSetFingerprint`；提供 `finish(succeeded: bool)` 与 `finish_full_sync(succeeded: bool)`，在释放文件监控守卫**之前**同步自检基线，消除守卫释放与文件监控防抖回调之间的竞态窗口；另提供 `sync_self_check_baseline_after_write(before: Option<&FileSetFingerprint>)` 供通过闭包申请守卫的 `fetch_cli_profile_models` 使用。
   - `commands/self_check_commands.rs` & `lib.rs`：新增并注册 `acknowledge_self_check_baseline` 命令（含 `acknowledge_self_check_baseline_inner` 供无 Tauri 宿主单测调用）。
   - `commands/{provider,connection,backup}_commands.rs` & `tray.rs`：各写入入口在结果确定后显式调用 `write_guard.finish(succeeded)`（`restore_backup` 调用 `finish_full_sync(succeeded)`）。
3. **前端层（`src/`）**：
   - `types/health.ts`：同步 `HealthCheckActionKind`、`HealthCheckAction` 及 `HealthCheck` 可选字段。
   - `services/tauri.ts` & `preview/mockTauriPreview.ts`：新增 `acknowledgeSelfCheckBaseline()` 及预览态 mock。
   - `composables/useHealth.ts`：新增 `acknowledgeBaseline()` 动作，与 `runExtended()` 共享 `busy` 互斥与 `stateSequence` 过期响应丢弃逻辑。
   - `components/HealthStatus.vue` & `App.vue`：错误/警告项置顶分组并直接展开详情、建议与快捷操作按钮；正常项保留在下方紧凑网格；`App.vue` 统一路由 5 类动作。

## 2. 公开 DTO 契约

### Rust (`src-tauri/crates/codex-relay-core/src/models/health.rs`)

```rust
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthCheckActionKind {
    OpenGlobalConfig,
    OpenBackups,
    OpenSettings,
    OpenConfigDirectory,
    AcknowledgeExternalModification,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckAction {
    pub kind: HealthCheckActionKind,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheck {
    pub id: String,
    pub label: String,
    pub level: HealthLevel,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<HealthCheckAction>,
}
```

### TypeScript (`src/types/health.ts`)

```ts
export type HealthCheckActionKind =
  | 'open-global-config'
  | 'open-backups'
  | 'open-settings'
  | 'open-config-directory'
  | 'acknowledge-external-modification'

export interface HealthCheckAction {
  kind: HealthCheckActionKind
  label: string
}

export interface HealthCheck {
  id: string
  label: string
  level: HealthLevel
  message: string
  details?: string[]
  suggestion?: string | null
  actions?: HealthCheckAction[]
}
```

向后兼容性：新增字段在 Rust 侧带 `#[serde(default, skip_serializing_if = ...)]`，在 TS 侧为可选属性；旧测试或正常检查项无需改动结构即可继续通过。

## 3. 各检查项详情与脱敏设计

严格遵守 `.trellis/spec/backend/error-and-logging.md` 与 `.trellis/spec/security/path-and-secret-safety.md`：

- 所有 `details` / `suggestion` 文本仅由安全元数据（受管文件名、安全截断后的 Provider ID、错误码、枚举状态、行号、计数、安全退出码）组成。
- 绝不包含 API Key、Bearer/Authorization、URL 原始值（避免查询参数或 userinfo 含密钥）、`auth.json` / `providers.json` 内容、原始 TOML 行文本或本地用户全路径（`HealthReport.config_directory` 已有独立字段，不在各卡片明细重复拼接路径）。
- 对来自配置文件的 `provider.id` 或 `model_provider` 值，经过 `sanitize_identifier_for_display()`（过滤控制字符并限制最长 64 字符）后再写入 `details`，避免损坏或异常配置污染界面。

检查项映射：

| 检查项 `id` | 异常状态 | `details` | `suggestion` | `actions` |
|---|---|---|---|---|
| `bootstrap` | Error | `错误码：<code>` | 检查应用数据目录权限或关闭占用进程后重新自检。 | — |
| `codex-home` | Error | `原因：目录不存在或不可读` / `原因：无法在目录内创建临时写探针` | 确认 Codex 配置目录存在且当前账户具备读写权限。 | `open-config-directory` |
| `app-data` / `backup-directory` / `log-directory` | Error | 同上安全读写原因 | 确认 Codex Relay 数据目录具备当前账户读写权限，且未被安全软件拦截。 | — |
| `config-file` | Warning | `检测文件：config.toml（尚未创建）` | 可前往全局配置新增首个 Provider 自动生成，或手动放入配置文件。 | `open-global-config`, `open-config-directory` |
| `auth-file` | Warning | `检测文件：auth.json（尚未创建）` | 在全局配置为 Provider 配置并应用 API Key 时会自动创建。 | `open-global-config` |
| `provider-list` | Error | `错误码：<code>` | 检查受管配置文件格式，必要时前往备份恢复还原最近备份。 | `open-backups`, `open-config-directory` |
| `config-parse` | Warning / Error | 缺失：`检测文件：config.toml（尚未创建）`；读取失败：`检测文件：config.toml（无法读取）`；TOML 无效：`检测文件：config.toml`、`错误码：INVALID_CONFIG_TOML`、可选 `错误位置：第 N 行附近存在 TOML 语法错误` | 修正 `config.toml` 语法错误后重新自检，或从最近事务备份恢复。 | `open-backups`, `open-config-directory` |
| `provider-configs` | Error | 逐条列出无效 Provider（上限 10 条 + 超出统计）：`Provider <safe_id>：<public_message>` | 前往全局配置修正或移除上述无效 Provider 配置。 | `open-global-config` |
| `active-provider` | Warning / Error | 不存在：`顶层 model_provider：<safe_id>`、`已定义 Provider 数量：N 个`；缺失：`config.toml 未设置顶层 model_provider`；无配置：`当前尚未定义任何 Provider` | 前往全局配置选择或新增一个有效 Provider。 | `open-global-config` |
| `provider-managed-state` | Error | `错误码：<code>` | 核对受管配置与偏好文件，必要时从备份恢复。 | `open-backups` |
| `managed-base-url` | Error | `当前 Provider：<safe_id>`、`状态：config.toml 中的 base_url 未匹配已保存的命名地址` | 前往全局配置将该地址命名纳管，或切换为已有命名地址。 | `open-global-config` |
| `provider-model-preference` | Error | `当前 Provider：<safe_id>`、`状态：尚未配置模型列表、默认模型或推理强度` | 前往全局配置为当前 Provider 选择默认模型与推理强度。 | `open-global-config` |
| `current-provider-key` | Error | `当前 Provider：<safe_id>`、`状态：auth.json 中的认证密钥未匹配已保存命名密钥` / `状态：未设置可用 API Key` | 前往全局配置导入当前认证密钥或切换为已保存的命名密钥。 | `open-global-config` |
| `auth-json` | Error | `当前 Provider：<safe_id>`、`检测文件：auth.json 缺少有效的 OPENAI_API_KEY` | 前往全局配置为当前 Provider 应用 API Key 以写入 `auth.json`。 | `open-global-config` |
| `auth-key-match` | Error | `当前 Provider：<safe_id>`、`状态：auth.json 当前认证密钥与已保存命名密钥不一致` / `状态：当前认证密钥缺失` | 前往全局配置导入当前认证密钥为命名密钥，或重新应用目标命名密钥。 | `open-global-config` |
| `autostart` | Warning | 不一致：`软件设置：已启用/未启用`、`Windows 实际状态：已启用/未启用`；错误：`错误码：<code>` | 前往设置与更新重新切换「开机自动启动」以同步系统状态。 | `open-settings` |
| `transaction-marker` | Error | `检测文件：transaction.json（存在未完成或回滚未确认的配置写入事务）` | 请先前往备份恢复核对并还原最近的完好备份，避免继续覆盖配置。 | `open-backups` |
| `backup-count` | Warning / Error | 过多：`当前备份数量：N 份（建议上限：20 份）`；失败：`错误码：<code>` | 前往备份恢复查看历史备份并按需清理旧备份。 | `open-backups` |
| `external-modification` | Warning | 按受管文件逐条输出变更：`config.toml：内容已变更` / `文件已新增` / `文件已移除` 等（四文件逐一比对，仅比对 `exists` 与 `sha256`）；读取失败时输出 `错误码：<code>` | 请核对上述文件变更是否符合预期；确认无误后可点击「确认并更新基线」，若非预期可从备份恢复。 | `acknowledge-external-modification`, `open-config-directory`, `open-backups` |
| `codex-cli` | Warning | Missing：`未在当前系统 PATH 中检测到 codex 可执行文件`；TimedOut：`执行 codex --version 超过 3 秒超时上限`；Failed(reason)：`探测结果：<reason>` | 如需使用 Codex CLI 或兼容性测试，请安装/修复 Codex CLI 并确认已加入 PATH；仅管理配置可忽略此警告。 | — |

## 4. 外部修改基线同步机制与权衡

### 4.1 比较语义（按文件内容，忽略纯 mtime 抖动）

```rust
fn file_content_diff(label: &str, before: &FileFingerprint, after: &FileFingerprint) -> Option<String> {
    match (before.exists, after.exists) {
        (false, true) => Some(format!("{label}：文件已新增")),
        (true, false) => Some(format!("{label}：文件已移除")),
        (true, true) if before.sha256 != after.sha256 => Some(format!("{label}：内容已变更")),
        _ => None,
    }
}
```

- 仅当存在状态或 SHA-256 发生变化时判定为外部修改。
- 避免杀毒软件、索引或编辑器未改内容直接保存导致的纯 mtime 误报。

### 4.2 应用内写入增量同步（`ManagedWriteGuard`）

```rust
pub struct ManagedWriteGuard {
    watch_guard: Option<ApplicationWriteGuard>,
    before: Option<FileSetFingerprint>,
    self_check_service: SelfCheckService,
    paths: AppPaths,
}
```

执行顺序：
1. 命令开始写操作前调用 `let write_guard = state.begin_application_write()?;`，记录写前 `before` 并持有 `FileWatchService` 的 `ApplicationWriteGuard`（此时 `in_progress > 0`，文件监控不会触发事件）。
2. 执行事务写入。
3. 写入完成后、释放守卫前调用 `write_guard.finish(succeeded)`：
   - `succeeded == false`：直接丢弃 `watch_guard`，绝不更新 `SelfCheckService.baseline`。
   - `succeeded == true`：重新读取当前四文件指纹 `after`，调用 `self_check_service.sync_baseline_for_application_write(before.as_ref(), &after)`，随后释放 `watch_guard`。
   - `sync_baseline_for_application_write` 规则：
     - 若 `baseline` 为 `None`：设为 `Some(after.clone())`。
     - 若 `baseline` 为 `Some(base)` 且 `before` 为 `Some(prev)`：对 4 个文件分别检查 `file_content_changed(&prev.<f>, &after.<f>)`，仅当某文件在本次应用写入中确实发生内容/存在性变化时更新 `base.<f> = after.<f>.clone()`；未触及的文件保持 `base.<f>` 不变。
     - 若 `before` 为 `None`（极罕见 IO 异常）：跳过更新，避免误覆盖未知基线。
4. `restore_backup` 调用 `write_guard.finish_full_sync(succeeded)`，在成功恢复后将全部 4 个文件基线更新为恢复后的状态。
5. `fetch_cli_profile_models` 因把 `|| state.begin_application_write()` 闭包传入 `codex-relay-core`，在 `connection_commands.rs` 中先采样 `before`，成功后调用 `state.sync_self_check_baseline_after_write(before.as_ref())`。

**权衡说明**：
- 相比在 `after_provider_mutation` 全量覆盖基线，增量同步既解决了 `apply_cli_profile_model` 等写入导致的误报（包含在 `Profiles` 触发自动扩展自检的场景下零竞态），又不会在用户尚未确认 `config.toml` 外部修改时，因修改 CLI Profile（仅改 `provider-preferences.json`）而意外抹掉 `config.toml` 的外部修改警告。
- `FileWatchService` 继续对 `WatchedFileKind::Profiles` 保持事件发射，确保 CLI Profiles 外部编辑实时刷新不受影响。

### 4.3 `run_critical_checks` 与 `acknowledge_self_check_baseline`

- `collect_critical_checks(true)` 仅在 `baseline.is_none()` 时初始化基线，防止主窗口二次挂载或重载静默吞掉外部修改。
- 新增 `SelfCheckService::acknowledge_external_modification(&self) -> Result<HealthReport, AppError>`：
  1. 重新计算四文件 `FileSetFingerprint::from_paths(...)`（IO 错误时直接返回 `Err`，不破坏原基线）。
  2. 写入 `baseline = Some(current)`。
  3. 执行 `self.run_extended_checks().await` 并返回最新 `HealthReport`。
- 新增 Tauri 命令 `acknowledge_self_check_baseline`，返回 `CommandResult<HealthReport>`；前端 `useHealth().acknowledgeBaseline()` 复用与 `runExtended()` 相同的 `busy` 保护与 `stateSequence` 防乱序覆盖。

## 5. 前端 UI 与交互设计

### `HealthStatus.vue` 分组与排序

- 按严重度分组：
  - `attentionChecks`：`error` 在前、`warning` 在后（保持各级别内原有顺序）。
  - `normalChecks`：`normal` 保持原有顺序。
- 当 `attentionChecks.length > 0` 时：
  - 上方渲染「需要关注的检查项」区域（卡片默认展开 `details` 列表、`suggestion` 建议与 `actions` 按钮，采用较宽卡片列宽 `repeat(auto-fit, minmax(26rem, 1fr))` 避免与单行正常卡片混排产生留白）。
  - 下方渲染「正常检查项」区域（沿用原有 `repeat(auto-fill, minmax(21rem, 1fr))` 紧凑卡片）。
- 当 `attentionChecks.length === 0` 时：直接渲染原有紧凑网格，视觉零回归。
- 所有 `<li class="health-check">` 均保留 `ref="checkElements"`、`data-check-id`、`data-level`、`data-targeted`、`tabindex="-1"`，确保 `SelfCheckErrorBanner` 点击「查看自检详情」的滚动聚焦行为继续有效。
- 新增事件 `@action="(kind: HealthCheckActionKind) => ..."`，保留 `@rerun` 与 `@open-providers` 向后兼容。
- 卡片按钮样式采用 Element Plus 轻量次级按钮（`acknowledge-external-modification` 可用 `type="warning" plain` 强调），`disabled` 与 `:loading` 联动 `busy`，保证键盘可达、明暗主题对比度清晰与窄屏折行自然。

## 6. 兼容性与回滚形态

- 改动不涉及磁盘配置格式变更或数据迁移，零持久化破坏风险。
- 如需回滚，仅回退代码提交即可，不影响用户 `.codex` 或 `%LOCALAPPDATA%\CodexRelay` 任何文件。
