# 设计方案：右下角浮层通知中心

## 1. 架构概览

在不引入 Pinia、且避免 Element Plus `ElNotification`（非原生按钮关闭、全局 `keydown` 监听与 `role="alert"` 写死）缺陷的前提下，采用应用级 `provide/inject` 通知中心 + 复用 Element Plus `<ElAlert>` 与原生 `<button>` 语义的轻量化设计：

```text
App.vue (provide notificationCenter)
 ├── AppNotificationCenter (右下角 fixed 浮层堆叠容器)
 │    └── FloatingNotificationItem (ElAlert + 原生关闭按钮 + 计时器/悬停/聚焦控制)
 ├── 各视图 / App.vue 中的 <AppNotification /> (默认 inline=false，无流内占位 DOM)
 │    ├── 存在全局中心：通过 watch 同步 upsert/sync 到 notificationCenter
 │    └── 独立挂载兜底（如单元测试无 App.vue）：降级为局部 fixed 浮层渲染，不占流且保留可测性
 └── ConfirmDialog.vue 中的 <AppNotification inline /> (inline=true，原位流内展示)
```

## 2. 模块与职责

### 2.1 `src/composables/useNotificationCenter.ts`

- 常量与类型：
  - `NOTIFICATION_CENTER_KEY: InjectionKey<NotificationCenter>`
  - `MAX_VISIBLE_NOTIFICATIONS = 4`
  - `SUCCESS_DISMISS_DELAY_MS = 5_000`
  - `NotificationLevel = 'success' | 'error'`
  - `NotificationEntry = { id: string; sourceKey: string; level: NotificationLevel; message: string; revision: number; createdAt: number }`
- 行为契约：
  - `provideNotificationCenter()` 创建并返回只读 `items` 及动作 `syncSource(sourceKey, payload)`、`dismiss(id)`、`clear()`。
  - `useNotificationCenter()` 返回注入实例或 `null`。
  - **同来源更新**：同一 `sourceKey` 推送新消息（文本变化或 `messageId` 变化）时原地更新并移至最新端（递增 `revision` 以重置成功计时器）；若 `message` 为空且 `level === 'error'`，或调用方主动清空错误状态，则移除该 `sourceKey` 对应的当前错误条目。
  - **跨切页保留成功通知**：当某个视图卸载时，仅清理其尚未解决的 `error` 条目（避免切到无关页面后仍残留旧页错误），**保留 `success` 瞬态通知**直至 5 秒自然消失或用户手动关闭，确保用户点击保存/切换后立刻切页仍能看到成功反馈。
  - **容量上限（4 条）**：新通知入队超出 `MAX_VISIBLE_NOTIFICATIONS` 时，优先淘汰最早的 `success` 通知；若全为 `error`，淘汰最早的一条。

### 2.2 `src/components/AppNotificationCenter.vue`

- 接收 `hasStatusBar?: boolean`（主界面为 `true`，引导页为 `false`）。
- 布局与定位：
  - `position: fixed; right: 1rem; z-index: 2900;`（低于 `ElConfigProvider` 的 `z-index: 3000` 对话框遮罩层，不压盖确认弹窗与模态编辑器，同时高于常规页面内容）。
  - `bottom: 3.1rem`（`hasStatusBar = true` 时稳稳位于底部 `AppStatusBar` 上方）；`bottom: 1rem`（无状态栏时）。
  - `width: min(24rem, calc(100vw - 2rem))`，`display: flex; flex-direction: column-reverse; gap: 0.55rem;`（最新消息在最靠近右下角或顶部，视觉稳定）。
  - 外层 `pointer-events: none`，单张卡片 `pointer-events: auto`。
  - `@media (max-width: 640px)` 下 `left: 0.75rem; right: 0.75rem; width: auto; bottom: 0.75rem`（无横向溢出）。
- 单条卡片行为与可访问性：
  - 使用 `<ElAlert :type="item.level" :title="item.message" :closable="false" show-icon />` 承载语义图标、主题色与文案；
  - 右侧叠加原生 `<button type="button" class="notification-close" aria-label="关闭通知">`（可键盘 Tab 到达，支持 Enter/Space，带 `:focus-visible` 焦点环，桌面点击目标清晰易点）；
  - 外层卡片承担 `:role="item.level === 'error' ? 'alert' : 'status'"` 与 `:aria-live="item.level === 'error' ? 'assertive' : 'polite'"`；
  - 成功通知 5 秒后自动调用 `dismiss(item.id)`；`mouseenter` / `focusin` 暂停计时，`mouseleave` / `focusout` 重新计时；同条目的 `revision` 变化时重置计时器；组件卸载清理全部定时器。
  - 主题与视觉：卡片背景使用 `--surface` / `--success-soft` / `--danger-soft` 结合 `1px solid` 语义边框与 `--shadow`，在浅色和 `prefers-color-scheme: dark` 下均保持高对比度。

### 2.3 `src/components/AppNotification.vue`

- Props：
  - `message: string | null`
  - `level: 'success' | 'error'`
  - `messageId?: number`（默认 `0`）
  - `inline?: boolean`（默认 `false`）
- 行为：
  - `inline === true`：原位流内渲染 `<ElAlert>`（仅用于 `ConfirmDialog.vue` 等需要贴近弹窗上下文的场景），保持可关闭、无障碍语义和自动/手动关闭规则。
  - `inline === false` 且存在注入的 `notificationCenter`：
    - 模板不渲染任何占位节点（零布局影响）；
    - 通过 `watch([message, level, messageId])` 将变化同步到 `notificationCenter`；
    - 组件卸载时只撤销本来源的 `error` 条目，让已展示的 `success` 通知走完自然倒计时。
  - `inline === false` 且无注入中心（视图单独挂载的单元测试或独立展示场景）：
    - 渲染一个脱离文档流的 `position: fixed` 右下角浮层容器与卡片，复用同一套计时、悬停/聚焦暂停和原生关闭按钮，保证不占文档流且既有视图单测直接可读。

### 2.4 视图与 `App.vue` 适配

- `src/App.vue`：
  - 调用 `provideNotificationCenter()`；
  - 在 `ElConfigProvider` 内挂载 `<AppNotificationCenter :has-status-bar="!startupLoading && !showOnboarding" />`；
  - 将 `App.vue` 顶部 `.banner-stack` 中不再占位的 `.app-notification-slot` 样式移除，只保留 `<AppNotification>` 同步 `appMessage` 到通知中心（或直接通过 `notificationCenter` 推送，同时保持简洁统一）。
- `src/components/ConfirmDialog.vue`：
  - 为 `<AppNotification class="dialog-error" :message="errorMessage" level="error" inline />` 显式传入 `inline`。
- 各视图（`ProvidersView`、`ConnectionsView`、`CliProfilesView`、`SettingsView`、`BackupsView`、`OnboardingView`）：
  - 现有的 `<AppNotification>` 无需大改调用契约即可全部自动切换为右下角浮层，零文档流占位。

## 3. 安全与规范边界

- 通知文案仍只展示前端/后端提供的安全中文消息，绝不显示 API Key、Authorization Header 或完整认证文件。
- 不新增全局 `keydown` 监听，避免与 `useImeEscapeGuard` 和 `ElDialog` Escape 行为冲突。
- 严格遵循 `vue-guidelines.md`（Composition API `<script setup lang="ts">`、显式导入 `ElAlert`、CSS 变量映射浅暗主题）。

## 4. 验证策略

按 `.trellis/spec/testing/verification.md`：
- **改动范围**：共享通知 composable、浮层通知中心、`AppNotification`、`App.vue`、`ConfirmDialog.vue` 与样式契约。
- **风险**：计时器泄漏、同来源/切页通知残留或误清、遮挡弹窗/状态栏、窄窗口横向溢出、既有视图测试回归。
- **选择的检查**：
  - 新增/更新 `src/composables/useNotificationCenter.test.ts`、`src/components/AppNotificationCenter.test.ts`、`src/components/AppNotification.test.ts`、`src/App.test.ts`、`src/style.test.ts`、`src/components/ConfirmDialog.test.ts`；
  - 运行受影响前端完整 Vitest 套件（`npm run test`）与 `npm run typecheck`、`git diff --check`；
  - 无需运行 Rust 与 release-console 检查（本次零 Rust/构建脚本改动）。
