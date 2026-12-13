# 实施计划与进度：UI、UX 与视觉系统优化重构

## 任务信息
- 任务路径：`.trellis/tasks/12-13-ui-ux-visual-refactor`
- 关联文档：`prd.md`、`design.md`
- 影响范围：纯前端 UI、组件拆分与样式体系（`src/`），不改动 Rust 后端、IPC 契约或安全策略。

## 阶段拆解（TDD：Red → Green → Refactor）

- [x] **阶段 1：设计系统底座与外壳精修**
  - 升级 `src/style.css` 浅色/暗色表面层级、阴影与对话框头尾分隔规范；
  - 更新 `src/components/AppSidebar.vue`（修正 CLI Profiles 提示文案为“独立 Profile 与模型命令”、增加左侧激活强调条与柔和 hover 过渡）、`src/components/AppStatusBar.vue` 与 `src/components/AppIcon.vue`。
- [x] **阶段 2：连接档案页与关联核对/处理体验重构**
  - Red：编写 `src/components/connections/ConnectionReferenceList.test.ts` 与 `ConnectionsView.test.ts`、`ConnectionBindingPanel.test.ts` 新增断言并确认失败；
  - Green：实现 `ConnectionReferenceList.vue` 结构化关联行（状态指示点 + 清晰文案 + 异常原因直出 + 独立右对齐操作按钮，彻底移除 `<ElTag>` 内嵌按钮），重构 `ConnectionsView.vue`（`computed` 派生视图模型 + 全部/需处理/未被引用筛选条 + 异常卡片左边框高亮）、`ConnectionReferenceRepairDialog.vue`（诊断摘要卡 + CLI 认证方式对比条 + 统一表单与影响提示卡）与 `ConnectionBindingPanel.vue`（异常告警表面与紧凑态告警标签）。
- [x] **阶段 3：CLI Profiles 工作台与模型命令弹窗重构**
  - Red：补充 `CliProfilesView.test.ts`（轻量客户端筛选与清空恢复）与 `CliProfileModelDialog.test.ts`（复制命令即时“已复制”反馈）并确认失败；
  - Green：重构 `CliProfilesView.vue`（紧凑页头数量徽章、扫描目录一键复制、轻量筛选框与跨页定位自动清空筛选）、`CliProfileList.vue`（独立 Profile 子卡片结构、三层清晰信息排布、醒目定位高亮）、`CliProfileModelDialog.vue`（默认模型摘要栏、候选选中指示点、复制即时图标反馈）与 `CliProfileCreateDialog.vue`（视口最大高度与正文滚动保护）。
- [x] **阶段 4：全局配置工作台与全站页面统一精修**
  - 升级 `ProvidersView.vue` 详情摘要卡片头、`ProviderList.vue` 卡片悬停层次、`ProviderEndpointControls.vue` / `ProviderCredentialControls.vue` 图标徽章与自定义细滚动条、`ProviderPreferenceControls.vue`、`ProviderAvailabilityPanel.vue` 按状态着色的结果左边框；
  - 统一 `SettingsView.vue`、`BackupsView.vue`、`AboutView.vue`、`HealthStatus.vue`、`BackupCard.vue` 页面内边距与悬停质感；
  - 补充 `src/preview/mockTauriPreview.ts` 开发态隔离预览的模型候选数据。
- [x] **阶段 5：验证、浏览器多视口走查与规范核对**
  - 根据真实 Chrome 预览走查结果完成二轮打磨：移除 `ConnectionReferenceList` 重复作用域/状态标签改用清晰状态点，为高频 `<ElTag>` 禁用切换闪烁过渡，修复 `delete-profile-btn`/`delete-archive-btn` 右对齐优先级，优化 `ConnectionBindingPanel` 桌面端单行右对齐，移除分段滚动条上的 `scrollbar-width: thin` 以启用全局圆角细滚动条。
  - 规范核对：本次严格遵循现有 `.trellis/spec/frontend/` 与 `.trellis/spec/project/` 契约，未引入新的跨层协议、状态存储或安全边界，无需修改规范文档。

## 验证证据
- 验证范围：纯前端 UI/组件/样式重构 → 运行完整前端类型检查、完整前端 Vitest 套件（含 `style.test.ts`、`element-plus-layout.test.ts` 与新增测试）、Vite 生产构建、`git diff --check` 及开发态多视口明暗主题浏览器走查；未改动 Rust 代码，未触发全仓 Rust 检查。
- `npm run typecheck`：退出码 0，无类型错误。
- `npm run test`：退出码 0，70 个测试文件 / 423 条测试全部通过（含新增 `ConnectionReferenceList.test.ts` 2 条及补充用例）。
- `npm run build:frontend`：退出码 0，1786 模块构建完成（`dist/assets/index-BGYwaQDi.css` 175.57 kB、`dist/assets/index-BBmmUbUD.js` 613.49 kB）。
- `git diff --check`：退出码 0，无空白/格式问题。
- 真实浏览器隔离预览（`npx vite --port 5179` + `?preview=references&theme=light|dark`，未触碰真实 `.codex` / `%LOCALAPPDATA%\CodexRelay`）：
  - `900×620` 浅色与暗色：检查全局配置、连接档案、CLI Profiles、关联处理弹窗与模型候选弹窗，布局层次清晰、无页面横向溢出（`docOverflow: 0, bodyOverflow: 0`）。
  - `580×680`（窄于 620px）暗色：检查顶部横向导航、连接档案 6 张卡片与长引用，确认 `cards: 6, clippedCards: 0, docOverflow: 0, bodyOverflow: 0`。
- 未覆盖范围：未运行真实 Tauri 原生窗口/系统托盘与 Windows 原生输入法验收（本次未改动 Rust 或窗口壳层）。
