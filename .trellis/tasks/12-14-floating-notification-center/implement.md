# 实施计划：右下角浮层通知中心

## 阶段与步骤

- [x] 阶段 1：激活 Trellis 任务并编写核心通知中心测试（Red）
  - 创建 `src/composables/useNotificationCenter.test.ts` 与 `src/components/AppNotificationCenter.test.ts` 并确认红灯。
- [x] 阶段 2：实现通知中心与浮层组件（Green）
  - 实现 `src/composables/useNotificationCenter.ts`（`provide/inject` 全局队列、同源更新、切页保留瞬态成功通知并清理旧页错误、最多 4 条优先保留错误）。
  - 实现 `src/components/AppNotificationCenter.vue`（右下角 `position: fixed` 悬浮堆叠、主界面避开底部状态栏、`pointer-events: none/auto`、不透明底板 `--surface-elevated`、原生关闭 `<button>`、5 秒自动消失与悬停/聚焦暂停计时、窄窗口适配）。
  - 改造 `src/components/AppNotification.vue` 支持默认浮层模式（汇入全局通知中心 + 独立挂载浮层兜底）与 `inline` 模式。
- [x] 阶段 3：接入 `App.vue` 与 `ConfirmDialog.vue` 并完善样式/测试（Green & Refactor）
  - 更新 `src/App.vue` 提供通知中心并挂载 `AppNotificationCenter`，移除流内 `.app-notification-slot` 占位样式。
  - 更新 `src/components/ConfirmDialog.vue` 为弹窗内错误显式添加 `inline`。
  - 更新 `src/components/AppNotification.test.ts`、`src/components/ConfirmDialog.test.ts`、`src/App.test.ts`、`src/style.test.ts`。
- [x] 阶段 4：验证、规范同步与收尾
  - 补充 `.trellis/spec/frontend/accessibility.md` 右下角浮层通知中心与内联弹窗错误契约。
  - 验证证据：
    - `npm run test`：72 个测试文件、454 个测试全部通过（退出码 0）。
    - `npm run typecheck`：首次发现 `useNotificationCenter.test.ts` 3 处 `TS2532`（`noUncheckedIndexedAccess`），修复后重跑 `npm run typecheck` 与 `npx vitest run src/composables/useNotificationCenter.test.ts`（5/5 通过）均退出码 0。
    - 改动仅涉及前端组件/composable/测试/规范，未改动 Rust 或构建脚本，按 `.trellis/spec/testing/verification.md` 无需运行 Rust 或全仓发布检查。
  - 精确暂存并提交工作改动，随后归档任务、记录会话日志并推送远端分支。
