# 实施计划：下线 CLI Profiles 模型发现与批量分组

## 当前状态

- 2026-12-10：用户确认并批准方案 A，任务已启动；开发前规范已加载。当前行为切片：CLI Profiles 页面不再显示模型发现/分组入口，普通创建入口继续可用。
- 红测：`npx vitest run src/views/CliProfilesView.test.ts -t 'CLI Profiles 工作区仅保留 Profile 管理入口'`，1 项按预期因发现页签文本失败。
- 绿测：同命令退出码 0，1 项通过、13 项按筛选跳过。
- 旧快照行为红测：`npm run test:rust:lib -- connection_service_tests::legacy_model_group_snapshot_is_preserved_but_not_applied_to_new_profile` 因旧 `initial_model` 被继承而失败；移除隐式应用后通过。随后补充连接档案删除清理断言，先因孤立 `orphan-slot` 快照保留而失败，按 `connection_id` 清理后该专项再次通过。
- 删除连接档案的清理回归：扩展同一临时路径测试后因 `orphan-slot` 快照未删除而失败；在连接档案删除事务中按 `connection_id` 清理后该专项通过。
- 普通 Profile 模型 ID：`npm run test:rust:lib -- connection_service_tests::create_cli_profiles_still_rejects_unsafe_model_ids_without_writing`，1 项通过。
- 前端相关层：`npx vitest run src/views/CliProfilesView.test.ts src/views/AboutView.test.ts src/views/OnboardingView.test.ts`，3 个测试文件共 19 项通过；`npm run typecheck` 通过。
- Rust：加入连接档案删除清理断言后，`cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core` 的 268 个库测试、5 个 connection_workflow、3 个 path_safety、6 个 provider_workflow 测试通过（共 282 项），2 个需用户提供本地 CLI 的 ignored 测试未运行；根 crate 45 项库测试通过，根 crate `cargo check` 与 core/root Clippy（`-D warnings`）通过；最终 rustfmt 检查与 `git diff --check` 通过。

## 阶段 1：收敛 CLI Profiles 页面

- [x] 修改 `src/views/CliProfilesView.vue`，移除发现页签/面板和发现专用代理 prop，保留 Profile 列表、空状态和连接档案批量创建。
- [x] 先更新 `CliProfilesView.test.ts`：验证有 Profile 和空列表状态均不显示发现/分组入口，普通创建入口保留。
- [x] 从 `App.vue` 移除仅传给 CLI Profiles 的 `networkProxyEnabled`。

## 阶段 2：移除前端发现/分组层

- [x] 删除 `ModelDiscoveryPanel.vue`、`ModelGroupCard.vue`、`SavedModelGroupCard.vue` 及发现面板测试。
- [x] 删除 `useModelGroups.ts`、其测试及 `types/modelGroups.ts`。
- [x] 从 `src/services/tauri.ts` 删除发现/分组 DTO 导入和 typed command wrappers。
- [x] 从开发预览 mock 中删除模型组样例、发现/分组 command cases 和类型导入。

## 阶段 3：移除 Tauri 与 Rust 发现/分组实现

- [x] 从 Tauri handler、command 模块和 `AppState` 移除发现/分组 command/service。
- [x] 删除发现/分组服务、专用 model DTO、网络枚举实现及对应 Rust 测试。
- [x] 将仍供普通 `create_cli_profiles` 使用的模型 ID 安全校验移至 CLI Profile 创建边界。
- [x] 移除旧 `modelGroups` 快照向新 Profile 写入初始模型的隐式路径；保留表单显式模型输入和原验证。

## 阶段 4：持久化兼容与规范

- [x] 保留连接快照存储字段及显式删除时的引用清理。
- [x] 添加旧快照保留、新建 Profile 不继承、Profile/连接档案删除清理及普通 Profile 模型 ID 拒绝服务用例。
- [x] 更新产品契约、架构、连接档案、备份、后端与安全规范，明确能力下线及快照兼容边界。
- [x] 全仓检索活动源码和当前规范中的旧 command/service 引用；保留归档历史及旧备份操作的显示映射。

## 验证命令

- `npx vitest run src/views/CliProfilesView.test.ts`
- `npm run typecheck`
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core`
- `cargo check --manifest-path src-tauri/Cargo.toml -p codex-relay`
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay --lib`
- `cargo clippy --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core -p codex-relay --all-targets --all-features -- -D warnings`
- `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`
- `git diff --check`

## 风险文件与回滚点

重点复核 `CliProfilesView.vue`、`App.vue`、`src/services/tauri.ts`、`mockTauriPreview.ts`、Tauri handler、`AppState`、连接服务和 `connection_state.rs`。普通 CLI Profile 的可选模型校验、档案 Key 创建/关联同步和用户环境变量事务必须继续通过。兼容测试确认旧快照保留后再删除服务文件；若根 crate 命令注册或核心 DTO 编译失败，先恢复相应导出边界并重新验证。

## 审查记录

- 用户选择并确认方案 A，审阅 PRD、设计与实施计划后回复“继续”。



