# 技术设计

## 现有上下文与复用边界

- 项目已在 `ProviderBaseUrlManagerDialog.vue`、`ProviderApiKeyManagerDialog.vue`、`ImportCurrentApiKeyDialog.vue`、`ProfileKeyDialog.vue` 等 7 处统一使用 Element Plus `ElDialog`（样式由 `src/style.css` 的 `.el-dialog` 统一接管）。
- 核对已安装 `node_modules/element-plus/es/components/dialog/src/dialog.d.ts`：`ElDialog` 支持 `modelValue`、`title`、`width`、`top`、`closeOnClickModal`、`closeOnPressEscape`、`showClose`、`destroyOnClose`、`@update:model-value`、`@opened`。
- 本次改造纯属前端展示与交互层重构，不触碰 Rust 后端、IPC 契约（`src/services/tauri.ts`）、持久化结构与事务边界。

## 组件设计

### 1. `ConnectionCreateForm.vue` + `ConnectionsView.vue`
- **组件接口**：
  - Props：`open: boolean`、`busy: boolean`、`errorMessage?: string | null`、`refreshing?: boolean`。
  - Emits：`create: [draft: Omit<CreateConnectionInput, 'expectedFiles'>]`、`cancel: []`、`refresh: []`。
- **弹窗结构**：
  - 使用 `<ElDialog :model-value="open" title="新建连接档案" width="min(36rem, calc(100vw - 2rem))" top="min(8vh, 3rem)" :close-on-click-modal="false" :close-on-press-escape="!busy" :show-close="!busy" destroy-on-close>`。
  - 内部保留 `<form :id="formId" novalidate @submit.prevent="submit">`，底部 `#footer` 提供「取消」与「创建档案」（绑定 `:form="formId"` / `native-type="submit"` 或显式点击调用 `submit()`，保证输入框按 Enter 与点击按钮一致触发提交）。
  - 当 `errorMessage` 非空时，在表单顶部渲染 `role="alert"` 提示条，并附带小型「刷新基线」按钮（触发 `emit('refresh')`，加载态绑定 `refreshing`，禁用态绑定 `busy || refreshing`），便于冲突后直接在弹窗内更新指纹并重试。
- **密钥与焦点生命周期**：
  - `open` 由 `false → true`：保存 `previousFocus`，重置 `draft` 与 `attempted`，`nextTick` 后经可清理 `focusTimer` 聚焦档案名输入框。
  - `open` 由 `true → false`：立即清空 `draft.apiKey = ''` 并重置字段，清理 `focusTimer`，`nextTick` 后若未卸载且 `previousFocus.isConnected` 则恢复焦点。
  - `submit()`：自身守卫 `if (props.busy) return`，**提交前不清空 `draft.apiKey`**，失败时保留用户输入。
  - `onBeforeUnmount` / `onScopeDispose`：`unmounted = true`，清理 `focusTimer`、`draft.apiKey = ''`、`previousFocus = null`。
- **`ConnectionsView.vue` 编排**：
  - 顶部按钮固定显示「新建档案」，点击调用 `openCreate()`（设置 `creating = true`、`createAttempted = false`）。
  - `create()` 调用前设置 `createAttempted = true`，将 `:error-message="createAttempted ? state.error.value : null"` 传给弹窗；成功时关闭弹窗并清空请求对象中的 `apiKey`。
  - 页级 `<AppNotification :message="creating && createAttempted ? null : state.error.value" level="error" />`，避免弹窗内外重复读屏告警。

### 2. `ProviderEditor.vue` + `ProvidersView.vue`
- **组件接口**：
  - Props：`open?: boolean`（默认 `true`，兼容单测直接挂载）、`mode: 'create' | 'edit'`、`provider: ProviderProfile | null`、`fingerprints: FileSetFingerprint | null`、`busy: boolean`、`errorMessage?: string | null`、`existingIds?: readonly string[]`、`modelCatalog?: readonly ModelCatalogItem[]`。
  - Emits：`submit: [input: CreateProviderInput | UpdateProviderInput]`、`cancel: []`。
- **弹窗结构**：
  - 使用 `<ElDialog :model-value="open" width="min(42rem, calc(100vw - 2rem))" top="min(6vh, 2.5rem)" :close-on-click-modal="false" :close-on-press-escape="!busy" :show-close="!busy" destroy-on-close>`。
  - 使用 `#header` 插槽展示标题（`新增 Provider` / `编辑 ${provider?.name}`）、`未保存更改` Tag 与简短副标题；`#footer` 放置「取消」与「保存 Provider」。
  - `errorMessage` 非空时在表单顶部显示 `role="alert"` 错误提示。
- **焦点、校验与密钥清理**：
  - 保留全部字段校验、ID 规范化、Fast 支持联动、以及校验失败自动聚焦首个 `[aria-invalid="true"]` 控件。
  - `open` 切换时管理 `previousFocus` 与 `focusTimer`（create 聚焦 `provider-id`，edit 聚焦 `provider-name`），关闭和卸载时清空 `draft.apiKey = ''` 并安全恢复焦点。
  - `submit()` 检查 `if (props.busy || !props.fingerprints) return`。
- **`ProvidersView.vue` 编排**：
  - 右侧 `<section class="provider-detail">` 直接渲染 `selectedProvider` 详情或空占位，不再被 `ProviderEditor` 整区替换。
  - 将 `<ProviderEditor>` 放置在视图底部弹窗区，`:open="Boolean(editorMode && providerState.fingerprints.value)"`；追踪 `editorSubmitted` 以仅在本次提交失败后向弹窗传递 `providerState.error.value?.message`。
  - 保持 `startCreating`、`providerCreated`、`createCancelled` 与 `OnboardingView` 的全部联动。

### 3. `ConnectionBindingPanel.vue` + `CliProfilesView.vue` / `ProvidersView.vue` / `CliProfileList.vue`
- **组件接口**：
  - Props：`target: string`、`kind: 'global' | 'cli'`、`disabled?: boolean`、`authMode?: ProfileAuthMode`、`connections?: ConnectionsController`（可选共享状态，缺省时内部回退 `useConnections()`）。
  - Emits：`saved: []`。
- **双态呈现**：
  - **页面内紧凑摘要条**（`<section class="binding-panel" :aria-label="`${target} 的连接档案关联`">`）：
    - 展示标题 `连接档案`、状态标签（`已关联` / `未关联`）、单行关联摘要（档案名 / 地址名 / Key 名，CLI 附带当前生效认证方式标签）以及右侧动作按钮（`修改关联` 或 `关联档案`）。
  - **编辑弹窗**（`<ElDialog>`）：
    - 标题：`关联连接档案 · ${target}`，宽度 `min(34rem, calc(100vw - 2rem))`。
    - 内容：级联选择器（连接档案、Base URL、Key，CLI 增加 `ProfileAuthModeSelect`）、`role="alert"` 错误提示（附「刷新」按钮便于冲突后刷新重试）、共享同步与 CLI 认证方式生效说明。
    - Footer：「取消」与「保存关联」。
- **状态同步规则**：
  - 已保存摘要从 `state.catalog` + `props.authMode`（优先于 `binding.authMode`）派生，完全只读。
  - 弹窗打开时从最新已保存状态初始化草稿（若当时未 dirty），保存 `previousFocus`；取消关闭时重置 `dirty = false`、`saveAttempted = false` 并回填已保存状态、恢复焦点。
  - 弹窗内一旦编辑（`dirty = true`），晚到的 `props.authMode` 或 `onProvidersChanged` 刷新不得覆盖草稿；未编辑时（`dirty = false`）晚到的 `props.authMode` 同步更新草稿中的认证方式与说明。
  - 保存成功后设置 `dirty = false`、`dialogOpen = false`，触发 `emit('saved')` 并恢复焦点；保存失败后保持弹窗打开、保留草稿和错误提示。
  - `props.target` 或 `props.kind` 变化时丢弃旧草稿并重新同步新目标（若使用局部 `useConnections()` 则刷新目录）。
- **`CliProfilesView.vue` 与 `CliProfileList.vue` 联动**：
  - `CliProfilesView` 持有单一 `useConnections()` 实例，在挂载和页面「刷新」时同步刷新，并通过 `:connections="connections"` 传入各卡片的 `ConnectionBindingPanel`。
  - `CliProfileList` 的 `restrictionText.connectionManaged` 更新为 `'Key 由连接档案管理，请在下方点击“修改关联”切换 Key 并保存。'`。

## 测试与验证策略

- 按 TDD 顺序先更新/补充针对三处弹窗化行为的测试（先红后绿）：
  1. `ConnectionCreateForm.test.ts` & `ConnectionsView.test.ts`：弹窗打开/关闭、冲突错误在弹窗内显示并刷新重试、Escape/取消/关闭/离开清空密钥、焦点恢复。
  2. `ProviderEditor.test.ts` & `ProvidersView.test.ts`：弹窗渲染、背后详情不消失、错误展示、Onboarding 自动打开与取消、关闭/卸载清理密钥与焦点恢复。
  3. `ConnectionBindingPanel.test.ts` & `CliProfilesView.test.ts`：卡片默认展示紧凑摘要条（不平铺下拉框）、点击「修改关联 / 关联档案」打开弹窗、原有认证方式优先级/草稿保护/冲突保留/取消丢弃草稿/目标切换全部覆盖。
- 静态与回归验证：`npm run typecheck`、受影响前端测试套件、`git diff --check`、密钥与未跟踪文件审计。
