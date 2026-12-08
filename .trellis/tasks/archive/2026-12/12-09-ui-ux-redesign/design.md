# 技术与体验设计：Codex Relay 桌面端 UI/UX 系统重构

## 1. 视觉与交互方向选型

对比两种可行桌面端方向：

| 维度 | 方向 A：左侧导航栏 + 结构化工作台（Windows Fluent / WinUI 3 桌面工具风格） | 方向 B：单行极简顶栏 + 图标工具区（macOS Settings 风格） |
|---|---|---|
| 空间效率（900×620 / 720×520） | 彻底释放全部纵向高度，全局配置首屏即可完整展示核心切换控件；720px 时自动收窄为紧凑图标导航轨 | 保留横向空间，但 7 个页面入口在 720px 难以平铺，必须折叠或隐藏为纯图标 |
| 概念清晰度（连接档案—全局配置—CLI Profiles） | 三者作为“配置工作台”下的同级分组入口一目了然，运维类功能归入“诊断与维护” | 仍需依赖二级菜单或弹出切换器表达分组关系 |
| Windows 桌面习惯 | 与 Windows 11 设置、Windows Terminal、Dev Home、VS Code 高度一致 | 更偏 macOS，次级运维入口可发现性弱 |

**选定方案：方向 A（左侧导航栏 + 结构化工作台 + 冷静精密石板蓝视觉系统）**。
理由：Codex Relay 是面向 Windows 10/11 的高频本地配置工具，拥有 7 个有明确职责的页面和 3 个并列的核心配置概念。左侧导航栏既能把三者关系讲清楚、让自检错误和更新提醒拥有常驻徽标，又能在 `900×620` 与 `720×520` 下释放关键的纵向操作空间。

## 2. 统一视觉设计系统（`src/style.css`）

### 2.1 语义色彩变量（浅色 / 深色）
保留全部已有 token 名称以兼容既有组件与测试，同时升级色板与分层变量：
- **表面层级**：
  - `--app-background`：浅色 `#f2f4f8` / 深色 `#0f141d`
  - `--surface`：浅色 `#ffffff` / 深色 `#161e2b`
  - `--surface-muted`：浅色 `#f7f9fc` / 深色 `#121824`
  - `--surface-hover`：浅色 `#edf2fa` / 深色 `#1e293b`
  - `--sidebar-bg`：浅色 `#eef1f6` / 深色 `#111722`
- **文字与边框**：
  - `--text-primary`：`#111827` / `#f1f5f9`
  - `--text-secondary`：`#526075` / `#94a3b8`
  - `--text-tertiary`：`#738299` / `#64748b`
  - `--border`：`#dde3ec` / `#263246`
  - `--border-strong`：`#c2ccd9` / `#3b4b64`
- **品牌与语义色**：
  - `--accent`：`#2563eb` / `#60a5fa`，`--accent-strong`：`#1d4ed8` / `#93c5fd`，`--accent-soft`：`#eff5ff` / `rgb(59 130 246 / 16%)`
  - `--success`：`#047857` / `#34d399`，`--success-soft`：`#ecfdf5` / `rgb(16 185 129 / 14%)`
  - `--warning`：`#b45309` / `#fbbf24`，`--warning-soft`：`#fffbeb` / `rgb(245 158 11 / 14%)`，`--warning-border`：`#f3d078` / `#78561e`
  - `--danger`：`#dc2626` / `#f87171`，`--danger-soft`：`#fef2f2` / `rgb(239 68 68 / 15%)`，`--danger-button-background`：`#c81e1e` / `#b91c1c`，`--on-danger`：`#ffffff`
- 深色主题同时支持 `@media (prefers-color-scheme: dark)` 与开发环境预览辅助属性 `:root[data-theme='dark']`（不干扰生产系统主题跟随）。

### 2.2 字体、间距与控件密度基线
- 字体族：`"Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI", system-ui, sans-serif`；等宽：`"Cascadia Code", "JetBrains Mono", Consolas, monospace`。
- 密度基线：`<ElConfigProvider :locale="zhCn" size="default">`；普通按钮/输入框/选择框 `min-height: 36px`，显式 `size="small"` 次要控件 `min-height: 32px`，正文不小于 `13px`。
- **关键修复**：移除 `@media (max-width: 720px) { .el-button { width: 100%; } }` 全局暴力规则，改由各容器按响应式布局合理排列，彻底根治 `720×520` 最小窗口按钮堆叠爆炸问题；同时保留窄视口（`<= 620px`）下的单列适配。
- 严格遵循 `Element Plus` 边界：不覆写 `ElButton` 装饰类的静态颜色；卡片布局写在 `:deep(.el-card__body)`。

### 2.3 图标系统
新增轻量 `src/components/AppIcon.vue`（纯内联 SVG 路径，使用 `stroke="currentColor"`，支持 `16px` / `18px` 尺寸），覆盖全部导航与状态语义图标（全局配置、连接档案、CLI Profiles、自检、备份、设置、关于、复制、外部链接、文件夹、刷新、警告、勾选等），完全跟随明暗主题与激活色。

## 3. 信息架构与组件边界图（Vue Best Practices 1.2）

### 3.1 应用壳层与导航映射
```text
App.vue (组合壳层，保持精简)
├── OnboardingView.vue (首次使用引导，含三概念图解与分层操作)
└── .app-shell (左侧导航 + 主工作区 + 底部状态栏)
    ├── AppSidebar.vue (左导航轨：配置工作台 / 诊断与维护 + 徽标 + 版本)
    │   ├── 全局配置 (activeNav = 'global')
    │   ├── 连接档案 (activeNav = 'connections')
    │   ├── CLI Profiles (activeNav = 'profiles')
    │   ├── 系统自检 (activeNav = 'health', 显示错误/警告计数)
    │   ├── 备份与恢复 (activeNav = 'backups')
    │   ├── 设置与更新 (activeNav = 'settings', 有更新时显示新版本徽标)
    │   └── 关于 (activeNav = 'about')
    ├── .workspace-column
    │   ├── UpdateAvailableBanner.vue (修复 ARIA role 冲突)
    │   ├── SelfCheckErrorBanner.vue (修复重复 alert role)
    │   ├── AppNotification.vue (支持错误手动关闭 + hover/focus 暂停自动消失)
    │   └── main.app-content (当前激活视图)
    └── AppStatusBar.vue (底部状态栏：当前生效 Provider + 自检快捷按钮 + 最近操作 + 打开目录)
```

响应式断点：
- `>= 860px`（含 `900×620` 默认窗口）：左侧 `180px` 完整文字导航轨。
- `640px – 859px`（含 `720×520` 最小窗口）：左侧 `58px` 紧凑图标轨（带 `title` 和 `aria-label`），为双栏内容区留足 660px+ 宽度！
- `< 640px`（窄视口）：顶部单行紧凑横向可滚动导航条，主内容单列排布。

### 3.2 各模块组件职责与 Props/Emits 契约

1. **`AppSidebar.vue`**
   - 职责：渲染分组导航、当前页标识（`aria-current="page"`）、自检徽标、更新徽标与品牌版本号。
   - Props：`activeSection`, `appVersion`, `activeProviderName`, `healthLevel`, `selfCheckErrorCount`, `updateVersion`
   - Emits：`select(section)`

2. **`AppStatusBar.vue`**
   - 职责：展示当前生效 Provider、可点击跳转的系统自检状态、最近操作摘要与打开配置目录快捷入口。
   - Props：`configDirectory`, `activeProviderName`, `operationText`, `healthLevel`, `healthLabel`
   - Emits：`openDirectory`, `openHealth`

3. **`ProvidersView.vue` + 子组件**
   - `ProviderList.vue`：高密度可拖拽/键盘排序的左侧列表；展示当前生效/查看中区分、配置完整性、精简一行摘要（host + 模型 + Fast），禁用按钮旁/提示给出原因，键盘排序增加 `aria-live` 播报。
   - `ProvidersView.vue`：右侧详情顶部合并“标题 + 状态徽标（当前已生效 / 当前正在查看）+ 主操作栏（设为当前生效 / 编辑 / 删除 + 禁用原因）”；紧接展示 `Base URL` & `API Key` 并排切换区（带 URL 复制和清晰“立即同步需重启 / 预选未生效”说明）、`ProviderPreferenceControls`（模型 / 推理强度 / Fast）、紧凑横排 `ConnectionBindingPanel`（带“有未保存更改”徽标与引用同步说明）及 `ProviderAvailabilityPanel`。
   - `ProviderEditor.vue`：编辑/新建表单，支持失焦规范化 ID、草稿变更提示、busy 态禁全控件与 loading 按钮、calm 信息条、编辑模式提示地址/密钥管理位置。
   - `ProviderBaseUrlManagerDialog.vue` & `ProviderApiKeyManagerDialog.vue`：新增空白行延后至交互或提交再校验；删除禁用按钮带明确原因；busy 期间禁止关闭；关闭恢复焦点；Key 复制提示 2.5s 自动消失并区分成功/失败态。
   - `ProviderAvailabilityPanel.vue` & `ProviderAvailabilityTraceDialog.vue`：清晰区分“API 最小连通测试”与“Codex 兼容性测试”；修复 `<pre>` 多余缩进，增加一键复制请求/响应。

4. **`ConnectionsView.vue` + `ConnectionCreateForm.vue`**
   - 2 列自适应卡片网格（`grid-template-columns: repeat(auto-fill, minmax(21rem, 1fr))`, `grid-auto-rows: max-content`），6 张以上卡片均按内容完整撑开无内部滚动。
   - 卡片展示地址名称预览、Key 名称预览（仅名称不含密钥）、被引用标签列表（区分全局与 CLI）以及禁用删除原因。
   - `ConnectionCreateForm.vue`：就地校验必填项与 HTTP(S) URL；提交失败保留非敏感字段，仅在成功/取消/卸载时清理敏感 Key。

5. **`CliProfilesView.vue` + `CliProfileList.vue` + `ModelDiscoveryPanel.vue` + `ProfileKeyDialog.vue`**
   - 视图内提供清晰两页签切换：`已配置 Profiles`（默认首屏，展示现有 Profiles 与已应用模型组，优先服务高频复制启动命令与管理认证）与 `模型发现与批量分组`（聚焦从连接档案获取 `/models`、逐 Key 状态进度、按模型集合分组与应用）。
   - 当某已应用模型组标记为 `stale` 时，卡片提供明确提示与一键跳转“重新获取模型”入口。
   - 修复 `CliProfileList` 的 `editBlocked` 禁用态一致性，增加“已复制”短时按钮反馈；优化 `ProfileKeyDialog` 保留输入错误反馈与更清晰的目标说明。

6. **`HealthStatus.vue` / `BackupsView.vue` / `SettingsView.vue` / `AboutView.vue`**
   - `HealthStatus.vue`：顶部摘要条（正常/警告/错误计数 + 检查时间 + 局部范围说明“仅本机自检，联网测试请前往全局配置”）+ 紧凑刷新按钮（不再全宽拉伸）+ 双列检测卡片（错误卡保留高对比度正文）。
   - `BackupsView.vue` + `BackupCard.vue`：新增 `src/utils/formatters.ts` 格式化本地时间与中文操作名称（保留原操作码作副标签），修复文件列表左对齐与恢复 loading 态。
   - `SettingsView.vue` + `ProxySettingsPanel.vue` + `UpdatePanel.vue`：新增未保存更改提示条与重置按钮；修正代理说明覆盖更新/Provider测试/模型获取并常驻“检测本机代理”按钮；修复 `UpdatePanel` 响应性、重复百分比和中文术语。
   - `AboutView.vue`：新增“三者协作关系”精简图解卡与配置目录一键复制。

## 4. 状态语义矩阵（贯穿全局）

| 状态 | 视觉表达（颜色 + 图标 + 文本，不单靠颜色） | 使用位置 |
|---|---|---|
| 当前已生效 | 翠绿实底/柔底徽标 + 实心圆点 + `当前已生效` | Provider 列表、详情顶栏、底部状态栏 |
| 正在查看（未生效） | 蓝灰中性徽标 + `正在查看 · 未生效` | 非当前 Provider 详情顶栏 |
| 有未保存更改 | 琥珀徽标 + `未保存更改` | 关联连接档案面板、设置页、编辑器 |
| 已写入需重启 | 琥珀信息条 + 明确文案（`请重启 Codex 后生效` / `请刷新终端环境` / `原终端重启 Codex 即可`） | Provider 切换/偏好反馈、CLI Profile 认证说明 |
| 配置不完整 / 已过期 | 琥珀/红徽标 + 具体原因 + 快捷修复入口 | Provider 详情、模型组卡片、连接档案删除限制 |

## 5. 开发态安全预览入口（与生产隔离）

新增 `src/preview/mockTauriPreview.ts`（仅含 `test-key-*-not-real` 与 `.example.test` 假数据，零真实路径、零真实凭据），在 `src/main.ts` 中通过：
```ts
if (import.meta.env.DEV && typeof window !== 'undefined') {
  const params = new URLSearchParams(window.location.search)
  if (params.has('preview')) {
    const { installPreviewMock } = await import('./preview/mockTauriPreview')
    installPreviewMock(params.get('preview') || 'default', params.get('theme'))
  }
}
```
实现：
- `vite build` 生产打包自动 tree-shake 剥离 `import.meta.env.DEV` 分支，确保预览代码**完全不进入生产包**。
- 开发态执行 `npm run dev:frontend` 后访问：
  - `http://localhost:1420/?preview=default`（丰富数据，含 6 张连接档案、多状态 Provider、CLI Profiles、备份与自检）
  - `http://localhost:1420/?preview=default&theme=dark`（深色主题预览）
  - `http://localhost:1420/?preview=onboarding`（首次引导态）
  - `http://localhost:1420/?preview=empty`（空状态）
  - `http://localhost:1420/?preview=error`（自检错误 + 更新提醒 + 导入密钥 + 挂起写入态）
- 改造前后对比均使用完全一致的数据集、窗口尺寸和明暗主题。

## 6. 兼容性与测试更新策略

- **零后端契约破坏**：`src/services/tauri.ts` 与全部 Rust command、DTO 和 `TransactionService` 语义 100% 保持不变。
- **测试保留与适配**：
  - `src/style.test.ts`、`src/element-plus-layout.test.ts`：保留所有密度基线（36px/32px）、暗色主题、焦点可见、禁用对比度、零按钮直接颜色覆盖、`:deep(.el-card__body)` 等安全与质量断言；仅同步因导航重构或布局优化而变更的纯结构选择器。
  - `src/App.test.ts`、`ProvidersView.test.ts`、`CliProfilesView.test.ts`、`OnboardingView.test.ts`、`BackupsView.test.ts`、`SettingsView.test.ts` 等：保留 100% 业务与安全断言（密钥不泄密、草稿保留/清理、确认对话框、刷新失败提示、晚响应丢弃等），并补充新增交互（未保存提示、CLI 页签切换、禁用原因展示、时间/操作名格式化等）测试。
