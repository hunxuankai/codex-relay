# 实施计划：多 Key 并行 CLI Profiles 批量创建、删除与模型分组按 Key 展开

## 阶段规划

| 阶段 | 内容 | 验证范围 | 状态 |
|---|---|---|---|
| 阶段 1 | Rust core：`create_cli_profiles`、`delete_cli_profile` 与 `GroupLaunchService` 同组多 Key 展开（TDD 红绿重构） | `cargo test -p codex-relay-core` | 已完成 |
| 阶段 2 | Tauri IPC 命令注册、`src/types`、`src/services/tauri.ts` 与 `mockTauriPreview.ts` | `cargo check --workspace --tests` + `npm run typecheck` | 已完成 |
| 阶段 3 | 前端 UI：`CliProfileCreateDialog`、`CliProfileList`/`CliProfilesView` 创建与删除、`ConnectionsView`/`App` 快捷入口 | Vitest 相关视图/组件测试 | 已完成 |
| 阶段 4 | 前端模型分组：`ModelGroupCard` 与 `ModelDiscoveryPanel` 按 Key 拆分并行展开与校验 | Vitest `ModelDiscoveryPanel.test.ts` + `useModelGroups.test.ts` | 已完成 |
| 阶段 5 | Check、规范更新、提交、归档与推送 | 按 `verification.md` 复核全受影响检查与 `git diff --check` | 已完成 |

## 验证范围与证据

- 改动范围：`codex-relay-core`（`models/connection.rs`、`services/connection_service.rs`、`services/connection_state.rs`、`services/group_launch_service.rs`）、Tauri IPC（`connection_commands.rs`、`lib.rs`）、前端组件与视图（`CliProfileCreateDialog.vue`、`CliProfileList.vue`、`CliProfilesView.vue`、`ModelGroupCard.vue`、`ModelDiscoveryPanel.vue`、`ConnectionsView.vue`、`App.vue`、`cliProfileNaming.ts`、`tauri.ts`、`types/connection.ts`、`mockTauriPreview.ts`）以及 `.trellis/spec/project/connection-model-groups.md`。
- 实际运行结果（全部退出码 0）：
  - `cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings`：通过（0 警告）
  - `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`：通过
  - `cargo test --manifest-path src-tauri/Cargo.toml -p codex-relay-core --quiet`：290 passed（272 unit + 18 integration，2 ignored 为显式 CLI 契约测试）
  - `cargo test --manifest-path src-tauri/Cargo.toml -p codex-relay --lib --quiet`：45 passed
  - `npm run typecheck`：`vue-tsc --noEmit` 通过
  - `npx vitest run src/components/connections/CliProfileCreateDialog.test.ts src/views/CliProfilesView.test.ts src/components/connections/ModelDiscoveryPanel.test.ts src/composables/useModelGroups.test.ts src/views/ConnectionsView.test.ts src/components/connections/ConnectionBindingPanel.test.ts src/App.test.ts`：8 files / 70 tests passed

## 进度日志

- 2026-12-10：创建任务 `12-10-multi-key-cli-profiles`，完成 `prd.md`、`design.md` 与 `implement.md`。
- 2026-12-10：完成阶段 1–4 实施与测试；修复 `PersistTargets` 参数聚合以通过 Clippy `-D warnings`，修复 Vitest 中 `ElSelect` 与 `teleport` stub 冲突，全部受影响前后端验证通过。
- 2026-12-10：同步更新 `.trellis/spec/project/connection-model-groups.md`，准备提交、归档与推送。
