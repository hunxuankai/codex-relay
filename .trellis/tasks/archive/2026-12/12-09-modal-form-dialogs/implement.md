# 实施与验证计划

## 当前阶段
阶段 3：三处表单弹窗化改造、受影响范围检查、规范同步及安全审计均已完成，准备执行工作提交、任务归档、会话日志记录与普通推送。

## 实施顺序
- [x] 读取前端/可访问性/密钥安全/工作流/验证规范，核对 Element Plus `ElDialog` 类型定义。
- [x] 完成 `prd.md`、`design.md` 与 `implement.md`。
- [x] 执行 `task.py start` 激活任务。
- [x] 切片 1（TDD）：改造 `ConnectionCreateForm.vue` 与 `ConnectionsView.vue` 为弹窗交互并补齐测试（先红后绿）。
- [x] 切片 2（TDD）：改造 `ProviderEditor.vue` 与 `ProvidersView.vue` 为弹窗交互并补齐测试（先红后绿）；同时修复同 ID Provider 后台刷新误重置编辑草稿与弹窗底部提交按钮跨 DOM 触发问题。
- [x] 切片 3（TDD）：改造 `ConnectionBindingPanel.vue`、`CliProfilesView.vue`、`CliProfileList.vue` 为紧凑摘要条 + 弹窗交互并共享 `useConnections` 状态（先红后绿）。
- [x] 阶段检查：运行受影响前端测试、`npm run typecheck`、样式契约测试、`git diff --check`、密钥与未跟踪文件审计，并同步更新 `.trellis/spec/frontend/vue-guidelines.md`。
- [ ] 完成工作提交、任务归档、会话日志提交与普通推送。

## 验证范围说明
- **改动范围**：仅限前端 Vue 组件与视图（`ConnectionCreateForm`、`ConnectionsView`、`ProviderEditor`、`ProvidersView`、`ConnectionBindingPanel`、`CliProfilesView`、`CliProfileList`）、对应 Vitest 单元测试与前端规范文档，无 Rust 后端、IPC 或构建配置变化。
- **风险**：弹窗开关与焦点恢复、卸载时 timer 清理、创建表单密钥清理与失败重试、弹窗底部按钮提交、后台刷新保护编辑草稿、`OnboardingView` 首次创建联动。
- **选择的最低充分检查**：
  - `npx vitest run src/components/connections/ConnectionCreateForm.test.ts src/views/ConnectionsView.test.ts src/components/ProviderEditor.test.ts src/views/ProvidersView.test.ts src/components/connections/ConnectionBindingPanel.test.ts src/views/CliProfilesView.test.ts src/views/OnboardingView.test.ts src/style.test.ts`
  - `npm run typecheck`
  - `git diff --check`、高置信度密钥扫描与 `git ls-files` 敏感文件检查

## 验证证据记录
- 切片 1（红 → 绿）：`ConnectionCreateForm.test.ts` + `ConnectionsView.test.ts` 先失败（4 failed，未渲染 `ElDialog` 及弹窗内刷新基线），改造后加 `v-if="open"` 确保关闭即卸载 DOM，7/7 通过。
- 切片 2（红 → 绿）：`ProviderEditor.test.ts` + `ProvidersView.test.ts` 先失败；改造为 `ElDialog` 且保留背后详情视图，后通过回归发现 `watch(() => [mode, id])` 返回新数组导致同 ID 后台刷新重置草稿以及 detached DOM 下 `form="id"` 底部提交按钮失效，修复为数组源 `watch([() => props.mode, () => props.provider?.id ?? null], ...)` 与底部按钮直连 `@click="submit"` 后全部通过。
- 切片 3（红 → 绿）：`ConnectionBindingPanel.test.ts` + `CliProfilesView.test.ts` 先失败（18 failed，原平铺 4 个下拉框），改造为紧凑摘要条 + `ElDialog` 并共享 `CliProfilesView` 的 `useConnections()` 后 26/26 一次通过。
- 最终联合验证（退出码均为 0，且此后生产代码与测试未再改动）：
  - `npx vitest run src/components/connections/ConnectionCreateForm.test.ts src/views/ConnectionsView.test.ts src/components/ProviderEditor.test.ts src/views/ProvidersView.test.ts src/components/connections/ConnectionBindingPanel.test.ts src/views/CliProfilesView.test.ts src/views/OnboardingView.test.ts src/style.test.ts`：8 文件、71 项测试全部通过。
  - `npm run typecheck`（`vue-tsc --noEmit -p tsconfig.app.json`）：退出 0，零类型错误。
  - `git diff --check`：通过，无空白符错误。
  - 高置信度密钥模式扫描（`src/`）：0 命中；`git ls-files` 敏感数据文件检查：0 命中（`NO_SENSITIVE_TRACKED_FILES`）。
  - 未触及 Rust 后端或安装包构建，不宣称已构建或更新已安装桌面实例。

## 提交计划
1. 工作提交：`refactor(ui): 将新建档案、Provider 编辑与档案关联表单改为弹窗`，精确暂存本次前端组件、视图、测试、前端规范与本任务材料。
2. 执行 `task.py finish` 与 `task.py archive 12-09-modal-form-dialogs` 并提交归档改动。
3. 使用 `.trellis/scripts/add_session.py` 记录会话日志并提交。
4. 核对远端上游分支，执行普通非强制 `git push` 并验证远端跟踪分支与本地 `HEAD` 一致。
