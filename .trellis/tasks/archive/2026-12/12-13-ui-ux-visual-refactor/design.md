# 设计文档：UI、UX 与视觉系统优化重构

## 1. 设计原则

1. **信息分层优先**：将“身份与状态”、“核心操作”、“结构化元数据”和“次级说明”清楚分开，减少同层级文字和徽章堆砌。
2. **异常一眼可见，正常保持克制**：失效/漂移关联、自检错误、配置不完整等异常状态通过柔和告警表面 + 强调边框 + 明确文本同时表达（不单靠颜色），正常状态维持安静简洁的桌面工具质感。
3. **原生桌面精工感**：延续 Windows 11 现代工作台语义，优化浅色与暗色主题的表面层级（画布 → 导航轨 → 卡片 → 嵌套容器）、细微边框对比与克制过渡，严格遵守 `prefers-reduced-motion: reduce`。
4. **向后兼容既有行为契约**：完整保留全部业务流程、`aria-label`、键盘导航、焦点恢复、IME Esc 守卫与安全边界。

## 2. 组件边界与职责映射（Vue Best Practices）

| 模块 | 文件 | 单一职责 | Props / Emits 契约 |
|---|---|---|---|
| 设计令牌与全局样式 | `src/style.css` | 唯一视觉变量事实源（浅色/暗色表面、语义色、阴影、Element Plus 令牌桥接、36px/32px 密度、弹窗基础排版） | 全局 CSS 变量与安全组件边界规则 |
| 应用外壳 | `src/App.vue`, `AppSidebar.vue`, `AppStatusBar.vue` | 桌面工作台导航、顶部通知栈、页面容器统一节奏与底部状态栏 | 保持既有 props/emits；修正 `AppSidebar` CLI 提示文案并强化激活指示 |
| 连接档案关联列表（新增） | `src/components/connections/ConnectionReferenceList.vue` | 结构化展示单档案的全局/CLI 登记关联、核对状态、异常原因与“定位目标/清理/处理”操作 | Props: `items: readonly ConnectionReferenceListItem[]`, `busy: boolean`；Emits: `locate: [scope, target]`, `repair: [state]` |
| 连接档案页 | `src/views/ConnectionsView.vue` | 档案总览、关联状态筛选条（全部/需处理/未被引用）、卡片网格编排与管理弹窗调度 | 使用 `computed` 一次性派生档案视图模型，消除模板重复查找 |
| 关联处理弹窗 | `src/components/connections/ConnectionReferenceRepairDialog.vue` | 失效记录清理与漂移配置重新关联的安全确认弹窗 | 保持既有 `reference`/`catalog` props 与 `close`/`saved` emits，重构内部视觉分层 |
| 关联摘要条 | `src/components/connections/ConnectionBindingPanel.vue` | 全局详情与 CLI 卡片内的紧凑关联状态摘要及编辑弹窗触发器 | 保持既有 props/emits，增强 `needsAttention` 告警外观与 `compact` 态可读性 |
| CLI Profiles 页 | `src/views/CliProfilesView.vue` | 页面头部、目录一键复制、轻量客户端筛选、分组构建与弹窗编排 | 保持既有 props/emits，筛选仅作用于展示列表、不改变分组语义与底层状态 |
| CLI Profile 列表 | `src/components/CliProfileList.vue` | 分组卡片与独立 Profile 子卡片展示（标题+命令条 / 元数据条 / 操作与关联） | 保持既有 props/emits 与定位聚焦逻辑，消除双分割线、强化定位高亮 |
| CLI 模型命令弹窗 | `src/components/connections/CliProfileModelDialog.vue` | 默认模型摘要、手动添加、联网获取、候选选择与带 `-m` 命令复制 | 保持既有 props/emits，增加选中反馈与复制即时反馈状态 |
| 全局配置工作台 | `src/views/ProvidersView.vue`, `ProviderList.vue`, `ProviderEndpointControls.vue`, `ProviderCredentialControls.vue`, `ProviderPreferenceControls.vue`, `ProviderAvailabilityPanel.vue` | 主从列表与详情控制组视觉精修、首屏压缩与状态可读性增强 | 严格保留所有既有 props/emits、按钮顺序与 `element-plus-layout.test.ts` 布局契约 |
| 其余工作台视图 | `HealthStatus.vue`, `BackupsView.vue`, `SettingsView.vue`, `AboutView.vue`, `OnboardingView.vue` | 统一页边距、标题层级、卡片质感与视觉节奏 | 不改变任何业务文案断言与 DOM 结构契约 |

## 3. 关键视觉与交互设计细节

### 3.1 连接档案页（`ConnectionsView.vue` + `ConnectionReferenceList.vue`）
- **结构化关联行**：每条引用渲染为独立的柔和行容器（`.ref-row`），根据状态区分普通行与告警行（`--warning-soft` + `--warning-border`）。
  - 文本完整保留既有可读格式（如 `全局：Provider A（provider-a） · 正常关联`、`全局：missing-a · 目标已不存在`、`CLI：work-primary-prod · 配置已变化`），同时通过视觉样式区分标题、状态徽章与次行异常原因，不再把按钮塞进 `<ElTag>`。
  - 右侧独立操作区放置 `定位目标` / `清理此记录` / `处理关联` 按钮，保持 32px 最小点击高度与完整 `aria-label`。
- **筛选条**：位于页头下方，提供 `全部档案 (N)`、`需处理 (M)`、`未被引用 (K)` 三个筛选切换按钮（`aria-pressed` 语义）。当存在需处理档案时自动高亮数量提示；仅当有档案时显示。

### 3.2 关联处理弹窗（`ConnectionReferenceRepairDialog.vue`）
- 顶部「诊断摘要卡」：展示状态 `ElTag`（`warning`/`danger`）+ 作用域和目标名 + 原因清单；CLI 重新关联时渲染清晰的「认证方式对比条」（`登记方式：xxx` → `实际方式：yyy`）。
- 中部「重新关联表单卡」：统一的 2 列（窄屏 1 列）选择网格，标签与间距与 `ConnectionBindingPanel` 一致。
- 底部「操作影响提示」：柔和信息框展示备份与生效说明；错误区使用全站统一红底红框 `role="alert"`。

### 3.3 CLI Profiles 工作台与模型弹窗
- **页头与工具条**：将 `inventory.codexHome` 与一键复制按钮合并到紧凑工具行；当 Profile 数 ≥ 2 时同排展示轻量筛选输入（支持按名称、供应商 ID、Host、模型 ID 过滤），过滤无结果时展示清晰空提示与“清空筛选”按钮。
- **卡片结构**：每个分组仍是 `ElCard`（保留 `[aria-label="连接档案分组：..."]`），内部每个 Profile 改为独立柔和子卡片（`border: 1px solid var(--border)` + `background: var(--surface-muted)` + `border-radius: var(--radius-md)`），去掉原有卡片内双分割线。
  - 顶行：Profile 名称 + 继承/异常标签（左）| 等宽命令预览 + 主色复制按钮（右）。
  - 中行：结构化元数据胶囊（路由、当前模型与来源、认证方式与 Key 匹配状态），不再混杂在标题行内。
  - 底部：操作按钮行（删除按钮靠右）+ `ConnectionBindingPanel` 插槽。
  - 定位态 `.profile-card--located`：柔和主题底色 + 左侧 3px 主题强调条 + 柔和外描边。
- **模型命令弹窗**：顶部默认模型胶囊栏；候选列表项采用清晰卡片选中态（强调边框 + 柔和强调底色 + 右侧状态标签）；点击“复制命令”后按钮短时切换为“已复制”图标反馈（2 秒恢复，组件卸载清理定时器）。

### 3.4 全局配置页与样式系统约束
- 严格遵循 `src/style.test.ts` 与 `src/element-plus-layout.test.ts`：
  - 不在 `<ElButton>` 装饰类上写直接 `color` / `background` / `border-color` 静态覆盖；
  - 所有卡片内容布局写在 `:deep(.el-card__body)`；
  - `ProviderList.vue` 保持 `.provider-actions button` 顺序为 `[编辑, 使用, 删除]`，`.provider-drag-handle` 保持 `flex: 0 0 36px; width: 36px;`；
  - `ProvidersView.vue` 保持 `.selected-provider-fields` 3 列与 `.provider-switch-controls` 2 列（620px 以下单列）；
  - `ProviderEndpointControls` / `ProviderCredentialControls` 保持 `ElSegmented size="small"` 与 `width: max-content`。

## 4. 验证策略（遵循 `.trellis/spec/testing/verification.md`）

改动范围为纯前端 UI、组件拆分与样式重构，不涉及 Rust 后端和发布控制台：
1. **TDD 新增/补充单元测试**：
   - 新增 `src/components/connections/ConnectionReferenceList.test.ts` 覆盖结构化关联行、异常原因展示、定位与处理事件；
   - 补充 `ConnectionsView.test.ts` 覆盖关联状态筛选（全部 / 需处理 / 未被引用）与结构化展示；
   - 补充 `CliProfilesView.test.ts` 覆盖轻量筛选与清空恢复；
   - 补充 `CliProfileModelDialog.test.ts` 覆盖复制命令后的即时反馈与卸载定时器清理；
   - 补充 `ConnectionBindingPanel.test.ts` 覆盖异常告警态样式与紧凑态展示。
2. **全量前端层验证**：
   - `npm run typecheck`
   - `npm run test`（完整前端 Vitest 套件，覆盖 `style.test.ts`、`element-plus-layout.test.ts` 与所有视图/组件测试）
   - `npm run build:frontend`（确保按需引入的 Element Plus 组件和生产构建正常、且 `mockTauriPreview` 仅开发态导入）
   - `git diff --check`
3. **开发态浏览器视觉与响应式走查**：
   - 启动 `npm run dev:frontend`，使用隔离假数据 `?preview=default|references|error|onboarding`（浅色 & 暗色）在 `900×620` 与 `580×680`（窄于 620px）下检查真实渲染与滚动，确保无横向溢出、卡片不裁切、弹窗正文可滚动且按钮可达。
