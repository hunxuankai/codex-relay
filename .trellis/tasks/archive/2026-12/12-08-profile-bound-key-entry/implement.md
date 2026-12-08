# 实施与验证记录

本任务是轻量缺陷修复：扩展现有只读限制枚举，复用列表、卡片说明和关联表单；不新增服务、持久化格式或写入流程。

## 顺序

- [x] 定位后端编辑保护与列表状态不一致，完成 PRD 收敛和方案审查；用户已授权实施。
- [x] Rust 行为切片：先验证绑定状态、未绑定隔离和只读文件边界的失败测试，再补齐列表状态。
- [x] Vue 行为切片：先验证已绑定卡片无旧编辑按钮及已有绑定表单可换 Key，再补提示和类型。
- [x] 运行最低充分检查、审查差异，更新相关凭据规范与 README。
- [x] 完成本地验收并提交代码，进入 `trellis-finish-work` 的归档、会话日志及普通推送步骤；最终远端一致性在收尾命令核验。

## 检查范围

改动范围为 CLI Profile 只读状态枚举、列表和卡片映射。主要风险是绑定状态遗漏、误禁用未绑定条目、序列化不一致或列表意外写入。测试通过 typed service mock 或 `AppPaths::for_test` 隔离。

- `npm run test:rust:lib -- cli_profile_service`：整个受影响服务模块。
- `npm run test:rust:lib -- connection_service_tests`：现有连接档案绑定消费者。
- `npm run test:rust:path-safety`：真实默认路径防护。
- `npm test -- src/views/CliProfilesView.test.ts` 与 `npm test -- src/composables/useConnections.test.ts src/components/connections/ModelDiscoveryPanel.test.ts src/services/tauri.test.ts`：卡片、绑定/刷新和 IPC 直接消费者。
- `npm run typecheck`：应用 TypeScript/Vue 检查。
- core package Clippy、相关 Rust 格式检查及 `git diff --check`。

## 检查点

- Rust 红色证据：`npm run test:rust:lib -- lists_bound_profiles_as_connection_managed_without_writing_state` 返回 1；实际 `restriction = null`，预期 `connectionManaged`。
- Rust 绿色证据：同一命令返回 0，1 项通过；已设置/缺失用户变量的绑定条目、未绑定条目、独立编辑保护、原文件和无秘密 DTO 断言全部通过。
- Vue 红色证据：`npm test -- src/views/CliProfilesView.test.ts` 返回 1，2 项因缺少绑定说明失败、7 项通过。
- Vue 绿色证据：补齐 TypeScript 枚举与卡片文案后同一命令返回 0，9 项全部通过；`npm run typecheck` 返回 0。
- 最终相关模块验证：`npm run test:rust:lib -- cli_profile_service` 返回 0（12 项）；`npm run test:rust:lib -- connection_service_tests` 返回 0（7 项）；`npm run test:rust:path-safety` 返回 0（3 项），默认路径哨兵不变。
- 前端直接消费者命令返回 0（4 文件、18 项；路径过滤同时匹配既有发布控制台 IPC 测试 6 项）；复用此前已通过且输入未变的页面 9 项及类型检查，总计前端 27 项。
- `cargo clippy --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --all-targets --all-features -- -D warnings` 返回 0。
- 首次 `cargo fmt --all --check` 因本次 Rust 格式差异返回 1；对 core 执行 formatter 后该检查返回 0。`git diff --check` 返回 0。
- 跟踪路径审查首次把既有 `dev-data/.gitkeep` 占位文件识别为需复核项，确认仅占位后排除；没有跟踪开发数据、认证库或构建产物。新增差异高置信度秘密前缀和 `OPENAI_API_KEY`/Authorization/Bearer 命中均为 0。
- 主会话审查：DTO 的 `ConnectionManaged`/`connectionManaged` 一致，只读加载偏好每列表一次，未绑定旧编辑保护与事务不变；“关于”页已有绑定不绕过旧入口的说明准确，无需修改。
- 仓库未设置本地 `origin/HEAD` 符号引用；`git ls-remote --symref origin HEAD` 已确认实际默认分支为 `main`，已配置上游为 `origin/main`。当前仅 `main` 分支和一个 worktree，无需合并或删除分支。
- 工作提交为 `dbbc707`（`fix(cli-profiles): 修复已关联档案的 Key 编辑入口`），仅包含本任务 7 个源代码/测试/文档文件；暂存差异检查通过。任务材料由归档步骤单独提交，日志随后提交，最后统一 push。
- 无需运行全仓发布门禁；本任务不生成安装包或操作真实配置。
