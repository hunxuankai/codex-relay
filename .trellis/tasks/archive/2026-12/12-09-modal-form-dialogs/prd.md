# 表单弹窗化改造

## 目标

将应用中三处平铺展示的表单交互统一改造为 `ElDialog` 模态弹窗，消除页面内容被平铺表单推挤、上下文割裂和列表重复表单噪音，与现有管理弹窗保持一致的交互心智、焦点管理与密钥安全边界。

## 需求

1. **新建连接档案弹窗化**（`src/components/connections/ConnectionCreateForm.vue` + `src/views/ConnectionsView.vue`）
   - 点击「新建档案」后以 `ElDialog` 打开创建表单，不再将表单平铺插入列表顶部或将按钮文案切换为「收起表单」。
   - 保留前端字段校验、遮挡密码输入（默认隐藏、支持显示切换）、`busy` 防重复提交、提交失败保留遮挡输入与错误提示、允许刷新指纹基线后重试，以及成功/取消/Escape/关闭/离开页面时清空草稿与密钥的完整契约。
   - 弹窗内展示保存失败或冲突错误信息，并提供冲突时的刷新操作入口，避免被遮罩挡在弹窗后方。

2. **新增 / 编辑 Provider 弹窗化**（`src/components/ProviderEditor.vue` + `src/views/ProvidersView.vue`）
   - 点击「新增」或「编辑」后以 `ElDialog` 打开编辑器，不再替换右侧 Provider 详情区。
   - 保留全部创建/编辑校验与业务行为：Provider ID 创建后只读、Wire API 固定 `responses`、编辑模式不渲染 URL/Key 管理入口、Fast 开关跟随偏好模型能力、创建后立即启用与当前 Provider 修改后立即同步勾选。
   - 兼容首次设置引导（`OnboardingView` → `startCreating`）：自动以弹窗打开新建 Provider，创建成功触发 `providerCreated`，取消或关闭触发 `createCancelled`。
   - 保存失败时保持弹窗打开并在弹窗内展示错误提示；关闭/取消/卸载时清空新增模式下的 `apiKey` 草稿并恢复焦点。

3. **连接档案关联摘要条 + 弹窗化**（`src/components/connections/ConnectionBindingPanel.vue` + `src/views/CliProfilesView.vue` + `src/views/ProvidersView.vue` + `src/components/CliProfileList.vue`）
   - 在 `ProvidersView` 详情页与 `CliProfilesView` 每个 Profile 卡片中，将原本平铺的 3~4 个下拉框、保存按钮和长段说明文案替换为紧凑的单行关联摘要条（展示已关联的档案/地址/Key/CLI 认证方式，或未关联状态）及「关联档案 / 修改关联」按钮。
   - 点击按钮后以 `ElDialog` 打开关联配置弹窗，承载全部级联选择、CLI 认证方式选择、同步与生效说明、错误提示及「取消 / 保存关联」操作。
   - 保留既有核心契约：实际扫描 `authMode` 优先于关联记录且读取不写入；编辑草稿期间晚到的扫描结果或后台刷新不覆盖草稿；冲突保存失败后保留弹窗、草稿与错误提示；取消关闭后丢弃未保存草稿；切换目标或全局/CLI 类型时重置草稿。
   - 在 `CliProfilesView` 中共享连接档案状态，避免每个 Profile 卡片重复触发列表查询与事件监听。
   - 更新 `CliProfileList` 中 `connectionManaged` 提示文案，引导用户通过下方「修改关联」弹窗切换 Key。

4. **交互、可访问性与视觉基线**
   - 三个弹窗统一遵循项目 `ElDialog` 约定：`:close-on-click-modal="false"`、`:close-on-press-escape="!busy"`、`:show-close="!busy"`、`destroy-on-close`、响应式宽度 `min(..., calc(100vw - 2rem))`。
   - 遵循 `.trellis/spec/frontend/accessibility.md`：打开时记录触发焦点并合理聚焦首控件，关闭时恢复焦点；延迟聚焦 timer 必须在 `onBeforeUnmount` 清理且阻止卸载后访问 DOM。
   - 遵循 `.trellis/spec/frontend/vue-guidelines.md`：桌面控件最小高度 36px（`small` 次要操作 32px），明暗主题 CSS 变量一致，900×620 与窄窗口无横向溢出。

## 非范围

- 不修改 `SettingsView` / `ProxySettingsPanel`、`ProviderEndpointControls` / `ProviderCredentialControls` / `ProviderPreferenceControls` 与 `ModelDiscoveryPanel` / `ModelGroupCard` 的平铺交互形式。
- 不修改 Rust 后端命令、存储格式、公共 DTO 或 `TransactionService`。

## 验收标准

- [x] `ConnectionsView` 点击「新建档案」弹出 `ElDialog`，支持完整校验、冲突失败保留遮挡密钥、弹窗内刷新基线重试，以及成功/取消/Escape/关闭/离开页面后清空密钥。
- [x] `ProvidersView` 点击「新增」「编辑」或由 `OnboardingView` 触发时弹出 `ElDialog`，背后详情视图不被替换；创建/编辑/取消/失败提示与密钥清理行为全部正确。
- [x] `CliProfilesView` 与 `ProvidersView` 中 `ConnectionBindingPanel` 默认仅展示紧凑关联摘要条与「关联档案 / 修改关联」按钮，点击后以 `ElDialog` 编辑并保存；原有认证方式优先级、草稿保护、冲突保留和目标切换契约全部通过。
- [x] 三个弹窗均具备焦点恢复与 `onBeforeUnmount` 清理，满足无障碍与明暗主题规范。
- [x] 受影响前端组件/视图测试与 `npm run typecheck` 全部通过，无真实密钥或无关改动混入。
