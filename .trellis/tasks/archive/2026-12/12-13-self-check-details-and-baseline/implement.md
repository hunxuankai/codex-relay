# 实施计划：自检详细信息与外部修改基线修复

## 行为切片与 TDD 顺序

按「红测试 → 绿实现 → 必要重构」逐切片实施；测试只验证公开接口与可观察行为，mock 仅限系统边界（`AutostartBackend`、`CodexCommandProbe`、`HealthClient`/Tauri IPC）。

### 切片 1：Core 健康模型与安全行号辅助

- **公开接口**：`codex_relay_core::models::health::{HealthCheck, HealthCheckAction, HealthCheckActionKind}`、`codex_relay_core::services::config_service::parse_document_error_line`
- **Mock 边界**：无（纯函数与 serde 序列化测试）
- **文件**：
  - `src-tauri/crates/codex-relay-core/src/models/health.rs`
  - `src-tauri/crates/codex-relay-core/src/services/config_service.rs`
- **清单**：
  - [x] 红：新增 serde 兼容性测试（旧 JSON 缺省反序列化、正常项省略空字段、带 `details`/`suggestion`/`actions` 序列化）及 `parse_document_error_line` 行号定位与不返回原文测试
  - [x] 绿：扩展 `HealthCheck` 模型与 `parse_document_error_line`
  - [x] 验证：`cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core -- models::health::tests services::config_service::tests`（15 通过）

### 切片 2：`SelfCheckService` 详情生成、脱敏与基线语义

- **公开接口**：`SelfCheckService::{run_critical_checks, run_extended_checks, sync_baseline_for_application_write, sync_baseline_full, acknowledge_external_modification}`
- **Mock 边界**：`FakeAutostartBackend`、`FakeCodexProbe`、临时目录 `AppPaths::for_test`
- **文件**：
  - `src-tauri/src/services/self_check_service.rs`
- **清单**：
  - [x] 红：编写 `self_check_service::tests` 行为测试：
    - 外部修改逐文件报告 `内容已变更` / `文件已新增` / `文件已移除`，纯 mtime 变化且 SHA-256 相同不误报，序列化结果不含任何 `test-key-*-not-real` 或文件内容/长度
    - 重复调用 `run_critical_checks()` 不覆盖已建立基线
    - `sync_baseline_for_application_write` 仅同步应用实际改动的文件，保留其他文件未确认的外部修改；`sync_baseline_full` 同步全部文件
    - `acknowledge_external_modification` 更新基线后返回 `external-modification` 为 `Normal` 的最新报告
    - `provider-configs`、`config-parse`、`active-provider`、`managed-base-url`、`provider-model-preference`、`current-provider-key`、`auth-json`、`auth-key-match`、`autostart`、`transaction-marker`、`backup-count`、`codex-cli`、`config-file`/`auth-file` 异常项均包含准确 `details`、`suggestion`、`actions`，且全量序列化不含测试密钥或原始 TOML 行文本
  - [x] 绿：实现详情构造、安全标识净化与基线更新逻辑
  - [x] 验证：`cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay --lib services::self_check_service::tests`（11 通过，1 ignored）

### 切片 3：`AppState` 写入守卫基线同步与 `acknowledge_self_check_baseline` 命令

- **公开接口**：`AppState::begin_application_write`（返回 `ManagedWriteGuard`）、`commands::self_check_commands::acknowledge_self_check_baseline_inner`、`commands::connection_commands::apply_cli_profile_model_inner`、`commands::provider_commands::*`、`commands::backup_commands::*`、`tray::start_provider_switch`
- **Mock 边界**：`FakeAutostartBackend`、`FakeCodexProbe`、临时目录 `AppPaths::for_test`
- **文件**：
  - `src-tauri/src/app_state.rs`
  - `src-tauri/src/commands/self_check_commands.rs`
  - `src-tauri/src/commands/connection_commands.rs`
  - `src-tauri/src/commands/provider_commands.rs`
  - `src-tauri/src/commands/backup_commands.rs`
  - `src-tauri/src/tray.rs`
  - `src-tauri/src/lib.rs`
  - `src-tauri/src/commands/mod.rs`
- **清单**：
  - [x] 红：在 `commands::tests` 新增端到端测试：
    - 先 `run_critical_self_check_inner` 建立基线 → 执行 `apply_cli_profile_model_inner` 成功 → `run_extended_self_check_inner` 中 `external-modification` 为 `Normal`
    - 外部修改 `config.toml` 后 → `apply_cli_profile_model_inner` 仅修改 `provider-preferences.json` → `external-modification` 仍只报告 `config.toml：内容已变更`（不误报 `provider-preferences.json`，也不掩盖 `config.toml`）
    - 写入失败（如外部修改冲突或校验失败）时不更新基线
    - 调用 `acknowledge_self_check_baseline_inner` 后 `external-modification` 恢复为 `Normal`
  - [x] 绿：实现 `ManagedWriteGuard`、接入全部写入命令与 `acknowledge_self_check_baseline` 注册
  - [x] 验证：`cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay --lib -- commands::tests services::self_check_service::tests tray::tests`（39 通过，1 ignored）

### 切片 4：前端类型、Service、Composable 与开发预览

- **公开接口**：`src/types/health.ts`、`src/services/tauri.ts::acknowledgeSelfCheckBaseline`、`useHealth().acknowledgeBaseline`
- **Mock 边界**：`HealthClient` / `@tauri-apps/api/core` `invoke` mock
- **文件**：
  - `src/types/health.ts`
  - `src/services/tauri.ts`
  - `src/composables/useHealth.ts`
  - `src/preview/mockTauriPreview.ts`
  - `src/services/tauri.test.ts`
  - `src/composables/resourceComposables.test.ts`
- **清单**：
  - [x] 红：为 `acknowledgeSelfCheckBaseline` IPC 映射及 `useHealth().acknowledgeBaseline()`（成功刷新、失败设错、并发防重入、过期响应丢弃）补充失败测试
  - [x] 绿：实现类型、IPC 封装、composable 动作与开发态预览 mock
  - [x] 验证：`npx vitest run src/services/tauri.test.ts src/composables/resourceComposables.test.ts`（28 通过）

### 切片 5：`HealthStatus.vue` 异常置顶展开与 `App.vue` 快捷动作路由

- **公开接口**：`HealthStatus.vue` props/emits（含 `action`）、`App.vue` 视图交互
- **Mock 边界**：`useHealth` / `useProviders` / `useSettings` / `useUpdater` mock（仅在 `App.test.ts` 保持现有边界）
- **文件**：
  - `src/components/HealthStatus.vue`
  - `src/App.vue`
  - `src/components/HealthStatus.test.ts`
  - `src/App.test.ts`
- **清单**：
  - [x] 红：为 `HealthStatus.vue` 与 `App.vue` 新增行为测试：
    - 错误项排在警告项前、警告项排在正常项前；同级别保序
    - 警告/错误卡片默认直接展示 `details`、`suggestion` 与 `actions` 按钮；正常卡片保持紧凑无多余详情块
    - 点击各类快捷操作发出对应 `action` 事件，`App.vue` 正确跳转到全局配置/备份恢复/设置与更新、打开配置目录或调用 `acknowledgeBaseline()`
    - `SelfCheckErrorBanner` 点击「查看自检详情」继续定位到目标错误卡片
  - [x] 绿：实现分组布局、展开详情样式、快捷操作按钮与 `App.vue` 动作分发
  - [x] 验证：`npx vitest run src/components/HealthStatus.test.ts src/App.test.ts`（37 通过）

## 验证与质量门禁

遵循 `.trellis/spec/testing/verification.md` 选择最低充分范围（不触发无关发布控制台或安装器全量）：

- **改动范围 → 风险 → 选择的检查**：
  - 改动跨越 `codex-relay-core`（模型与配置行号辅助）、`src-tauri`（自检、基线守卫、命令、托盘）和前端自检视图/状态，涉及跨层 DTO 与秘密脱敏边界。
  - 后端验证：
    - `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core models::health::tests services::config_service::tests`
    - `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay --lib`
    - `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target --test path_safety`
    - `cargo clippy --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core -p codex-relay --all-targets -- -D warnings`
    - `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`
  - 前端验证：
    - `npx vitest run src/components/HealthStatus.test.ts src/components/SelfCheckErrorBanner.test.ts src/composables/resourceComposables.test.ts src/services/tauri.test.ts src/App.test.ts`
    - `npm run typecheck`
  - 通用审计：
    - `git diff --check`
    - 核查测试/报告无真实密钥或测试密钥泄漏，核查规范是否需要同步更新（`.trellis/spec/backend/service-boundaries.md` / `.trellis/spec/project/architecture.md`）。

## 回滚点

- 每个切片完成后保持测试绿灯；如某切片回归可只回退该切片对应文件，不影响用户数据与既有配置。
