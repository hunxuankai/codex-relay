# 实施计划与进度

## 阶段划分

- [x] 阶段 1：Rust Core 模型、偏好校验、服务排序与删除清理（TDD）
- [x] 阶段 2：Tauri Command 注册与后端测试
- [x] 阶段 3：前端类型、IPC、Composable、组件与视图排序交互及测试
- [x] 阶段 4：规范更新与全量门禁验证（`npm run check`）
- [x] 阶段 5：本地普通 Release + NSIS 打包（`npm run build`）及产物元数据核验
- [x] 阶段 6：提交、归档、会话日志与远端推送核验

## 验证策略

- 改动范围：跨 Rust core（preferences / transaction / backup / cli_profile_service / connection_service / provider_service）、Tauri command、Vue 前端（types / tauri / formatters / useCliProfiles / CliProfileList / CliProfilesView / mockTauriPreview）及打包交付。
- 风险：偏好兼容解析、外部修改冲突与写锁基线、旧 Provider 投影误落盘、拖拽事件冒泡冲突、打包门禁。
- 检查计划：开发阶段跑针对性 Rust/Vitest/typecheck 测试；进入打包前触发全量 `npm run check`（满足 `.trellis/spec/release/tauri-nsis.md` 与 `.trellis/spec/testing/verification.md` 打包门禁），通过后执行无私钥 `npm run build` 并核对主程序与 NSIS 安装包元数据。

## 进展记录

- 2026-12-13：完成需求分析、代码调研、PRD/Design/Implement 编写并启动任务。
- 2026-12-13：完成阶段 1–3（Rust core 偏好持久化与校验、`CliProfileService::reorder` 协调事务、删除清理、`reorder_cli_profiles` Tauri command、前端分组与组内拖拽/键盘排序及测试）并同步更新 `.trellis/spec/project/connection-cli-profiles.md`。
- 2026-12-13：完成阶段 4 全量门禁（首次 `npm run check` 中 Trellis 8/8、前端主应用 433/433、release-console 107/107 全部通过，Rust Clippy 捕获 1 处测试内 `field_reassign_with_default`；修正后复跑 `npm run check:rust` 退出 0，workspace 测试 560 passed / 0 failed / 4 ignored，其中 `path_safety` 3/3 通过）。
- 2026-12-13：提交功能改动 `025979fb1bb139617be99c07c491caae41e7b042`，并在无更新私钥环境执行 `npm run build`（退出 0），生成 `CodexRelay.exe`（21930496 字节，SHA-256 `E34886FFDFB77BB04E0204408EF8D3A729EB204F6097433D318619CE5CC9B7B0`）与 `Codex Relay_0.7.0_x64-setup.exe`（5211197 字节，SHA-256 `F657D9CACD4851FA86DE27BC697DAC7B96370F2F3111D46CBB42D5789CBF19DC`）。
- 2026-12-13：准备执行任务归档、会话日志记录与远端推送核验。

