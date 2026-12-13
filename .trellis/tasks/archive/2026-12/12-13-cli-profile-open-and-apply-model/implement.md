# 实施计划与进度

## 阶段划分（TDD 顺序）

1. **后端 Core 与 App 命令（Red → Green → Refactor）**
   - [x] 为 `CliProfileService::resolve_profile_file` 编写路径安全与打开解析测试，实现方法并在 `AppState` / `cli_profile_commands` / `lib.rs` 接入 `open_cli_profile_file`。
   - [x] 为 `ConnectionService::apply_cli_profile_model` 编写测试（未绑定、已绑定未漂移同步 `profile_sha256`、已漂移不伪造指纹、未知 TOML 保留、旧 Provider 投影不误写盘、非法模型/含凭据/缺失文件/损坏 TOML/指纹冲突/备份恢复），实现方法并在 `connection_commands` / `lib.rs` 接入 `apply_cli_profile_model`。
   - [x] 在 `src-tauri/src/commands/mod.rs` 增加两个新命令的集成测试（含无路径/密钥泄漏断言）。

2. **前端类型、IPC、组件与视图（Red → Green → Refactor）**
   - [x] 更新 `src/types/connection.ts`、`src/services/tauri.ts` 与 `src/preview/mockTauriPreview.ts`，补充 `tauri.test.ts` / `connection.test.ts` 断言。
   - [x] 更新 `src/composables/useCliProfiles.ts`、`src/components/CliProfileList.vue`、`src/components/connections/CliProfileModelDialog.vue`、`src/views/CliProfilesView.vue`。
   - [x] 补充 `CliProfileModelDialog.test.ts` 与 `CliProfilesView.test.ts` 测试。

3. **规范同步与最低充分验证**
   - [x] 更新 `.trellis/spec/project/connection-cli-profiles.md`。
   - [x] 运行受影响范围 Rust/前端测试、类型/Clippy/格式检查与安全审计。
   - [x] 已提交代码与规范改动（`8ca247c`），准备归档、记录会话日志并推送远端。

## 验证范围与证据

- **改动范围 → 风险 → 最低充分检查**：
  - 改动涉及 `codex-relay-core`（路径解析、协调事务 TOML 局部更新与绑定指纹同步）、`src-tauri`（`notepad.exe` 启动、Tauri 命令与写入守卫）、Vue 前端交互与 IPC 边界及契约规范。
  - 核心风险为路径穿越/符号链接误打开、凭据/路径泄漏、TOML 损坏覆盖、连接引用指纹漂移、旧版 Provider 投影误写盘及弹窗交互回归。
- **实际执行并全部通过的检查**：
  - `cargo fmt --manifest-path src-tauri/Cargo.toml --check`：退出 0。
  - `cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings`：退出 0。
  - `cargo test --manifest-path src-tauri/Cargo.toml -p codex-relay-core -- cli_profile_service connection_service_tests connection_reference_tests`：56 passed, 0 failed。
  - `cargo test --manifest-path src-tauri/Cargo.toml -p codex-relay-core --test path_safety --test connection_workflow`：3 passed (`path_safety`) + 5 passed (`connection_workflow`)。
  - `cargo test --manifest-path src-tauri/Cargo.toml -p codex-relay -- commands::tests app_state::tests`：17 passed, 0 failed。
  - `npx vitest run src/services/tauri.test.ts src/services/connection.test.ts src/components/connections/CliProfileModelDialog.test.ts src/views/CliProfilesView.test.ts src/element-plus-layout.test.ts`：6 files, 56 passed, 0 failed（修剪 EOF 空行后复跑 `CliProfileModelDialog.test.ts` 2 passed）。
  - `npm run typecheck`：退出 0。
  - `git diff --check`：退出 0。
- **未覆盖边界**：未在当前自动化检查中实际启动 Windows 桌面 `notepad.exe` 窗口进行人工 GUI 观察（`notepad_command` 单参数契约与路径安全解析已由单元测试覆盖）。
