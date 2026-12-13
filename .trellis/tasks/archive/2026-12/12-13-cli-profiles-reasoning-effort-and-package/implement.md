# 实施计划与进度

## 阶段划分

- [x] 阶段 1：Rust Core 模型、分层读取、选项推导与协调事务写入（TDD）
- [x] 阶段 2：Tauri Command 注册与后端命令测试
- [x] 阶段 3：前端类型、IPC、组件（卡片显示与快捷更改 + 模型对话框切换）、视图编排及预览 mock 与测试
- [x] 阶段 4：更新规范 `.trellis/spec/project/connection-cli-profiles.md` 与全量门禁验证（`npm run check`）
- [x] 阶段 5：本地普通 Release + NSIS 打包（`npm run build`）及产物元数据核验
- [x] 阶段 6：提交、归档、会话日志与远端推送核验

## 验证策略

- 改动范围：跨 `codex-relay-core`（`models/cli_profile.rs`、`models/connection.rs`、`services/cli_profile_catalog.rs`、`services/cli_profile_service.rs`、`services/connection_service.rs`）、Tauri command（`commands/connection_commands.rs`、`lib.rs`）、Vue 前端（`types`、`services/tauri.ts`、`components/CliProfileList.vue`、`components/connections/CliProfileModelDialog.vue`、`views/CliProfilesView.vue`、`preview/mockTauriPreview.ts`）、规范文档及 Windows Release/NSIS 打包。
- 风险：敏感值通过 `model_reasoning_effort` 泄漏、TOML 格式/注释破坏、外部修改漂移被误同步、旧 Provider Key 投影意外落盘、打包门禁不完整。
- 检查计划：开发阶段运行针对性 Rust/Vitest/typecheck；打包前执行全量门禁，随后执行 `npm run build` 并核对主程序与 NSIS 安装包元数据。

## 进展记录

- 2026-12-13：完成需求分析、代码调研、PRD/Design/Implement 编写并启动任务。
- 2026-12-13：完成阶段 1–3（Rust core `CliProfile` 推理等级分层读取、目录/通用选项推导与密钥防泄漏、`ConnectionService::apply_cli_profile_reasoning_effort` 协调事务及与 `apply_cli_profile_model` 共享安全写入流程、`apply_cli_profile_reasoning_effort` Tauri command、前端卡片模型后括号显示当前等级与快捷下拉切换、模型对话框内分段切换与恢复继承默认、预览 mock 与前后端测试），同步更新 `.trellis/spec/project/connection-cli-profiles.md`。
- 2026-12-13：完成阶段 4 全量门禁（工具链 `rustc 1.97.1` / `clippy 0.1.97`）：
  - `npm run test:trellis`：8/8 通过；
  - `npm run typecheck`：通过；
  - `npx vitest run`：70 文件、436/436 通过；
  - `npm run typecheck:release-console`：通过；
  - `npm run test:release-console`：17 文件、107/107 通过；
  - 首次全量 `npm run check` 在 `cargo fmt --all --check` 发现 3 个 Rust 文件格式差异；执行 `cargo fmt --all` 后复跑 `npm run check:rust` 退出 0（依赖图检查通过、`cargo fmt --all --check` 通过、workspace Clippy `-D warnings` 0 警告、workspace Rust tests 563 passed / 0 failed / 4 ignored，其中 `path_safety` 3/3、`connection_workflow` 5/5、`provider_workflow` 10/10）；`git diff --check` 与高置信度密钥前缀扫描通过。
- 2026-12-13：完成阶段 5 本地打包 `npm run build`（退出 0）：
  - `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe`：21,987,840 字节，最后写入 `2026-12-13 23:34:52 +08:00`，SHA-256 `5F23C7A10BABF57FC3240C0600230CA84CC904E0B6D86933DE671ABEDE4B2F5D`；
  - `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe`：5,213,586 字节，最后写入 `2026-12-13 23:34:52 +08:00`，SHA-256 `D4F522F4F2933533FCF7A9BBE0CD6A247841EB4C4C79334D94251F676D031D85`。
  - 注：本次仅完成本地构建产物生成，未执行真实 Windows 隔离安装/升级/卸载与 Authenticode 签名。
- 2026-12-13：准备执行阶段 6 提交、归档、会话日志记录与远端推送核验。
