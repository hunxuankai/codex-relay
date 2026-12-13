# PRD：从用户体验角度优化与重构 UI、UX 与视觉体系

## 1. 背景与目标

Codex Relay 近期新增了多项核心能力，包括：
- 连接档案的关联健康核对（正常关联 / 目标已不存在 / 配置已变化 / 暂无法核验）、缺失记录清理与显式重新关联处理；
- CLI Profiles 按连接档案分组展示、批量从连接档案创建、单条删除与模型候选 / `-m` 命令覆盖弹窗；
- 全局配置拖拽排序、Fast 服务层控制、连通性/兼容性测试与请求响应追踪等。

随着功能快速丰富，现有桌面界面在**视觉层次、信息密度、异常状态可见性、跨页面一致性与操作效率**方面出现明显短板：
1. **连接档案页**将每个关联状态与操作按钮（“定位目标”“处理关联”“清理此记录”）硬塞进窄小的 `<ElTag>` 内，视觉拥挤错行；档案较多时缺乏异常总览与快捷筛选。
2. **关联核对与处理弹窗**（`ConnectionReferenceRepairDialog`）以裸段落和裸列表堆叠，缺少诊断摘要、CLI 认证方式漂移对比与影响提示分层。
3. **连接档案关联条**（`ConnectionBindingPanel`）在异常态下与正常态视觉区分不足，在 CLI 卡片的紧凑模式中缺少醒目告警标识。
4. **CLI Profiles 页面**顶部存在三层零散文字占用首屏空间；卡片内标题、模型、路由与状态标签混排在同一行，且组内与卡内双层分割线混淆边界；定位高亮不够醒目；模型命令弹窗选中态弱且复制后无即时反馈。
5. **全局配置页与全站视觉系统**各页面头部节奏、卡片质感、表面层级、状态强调和明暗主题对比度仍有提升空间，且 `AppSidebar` 仍残留旧文案（“独立 Profile 与分组”）。

**唯一目标**：在不破坏任何既有业务契约、安全边界、键盘可访问性与测试门禁的前提下，系统性优化和重构 UI、UX 与视觉体验，使软件更直观、高效、精致且一致。

## 2. 范围与非目标

### 本次范围
1. **全局视觉与设计系统**：精炼 `src/style.css` 明暗双主题色彩阶梯、阴影、对话框规范、过渡与全站页面头部节奏；微调 `AppSidebar`、`AppStatusBar`、`App.vue`。
2. **连接档案与关联处理**：
   - 抽离 `ConnectionReferenceList` 结构化关联列表组件，替换 `<ElTag>` 嵌按钮布局；
   - `ConnectionsView` 增加紧凑关联状态筛选条（全部 / 需处理 / 未被引用）与异常卡片高亮；
   - 重构 `ConnectionReferenceRepairDialog` 诊断摘要、模式对比、表单与提示分层；
   - 升级 `ConnectionBindingPanel` 正常态与异常告警态视觉区分。
3. **CLI Profiles 工作台与模型命令**：
   - `CliProfilesView` 整合紧凑页头、扫描目录（可一键复制）与轻量客户端筛选；
   - 重构 `CliProfileList` 独立子卡片结构、三层清晰信息排版与醒目定位高亮；
   - 优化 `CliProfileModelDialog` 摘要栏、选中卡片反馈与即时复制确认。
4. **全局配置工作台与常规视图**：
   - 优化 `ProvidersView` 详情摘要头、`ProviderList` 卡片层次与拖放视觉反馈、`ProviderEndpointControls` / `ProviderCredentialControls` / `ProviderPreferenceControls` / `ProviderAvailabilityPanel` 视觉精致度；
   - 统一 `HealthStatus`、`BackupsView`、`SettingsView`、`AboutView`、`OnboardingView` 页面节奏与视觉细节。

### 非目标
- 不修改 Rust 后端、Tauri IPC 命令签名、持久化 schema 或事务回滚逻辑；
- 不新增未批准的网络请求、密钥持久化或自动修复行为；
- 不修改现有敏感数据脱敏、路径保护与 `ElConfigProvider size="default"`（36px/32px 点击目标）基线。

## 3. 验收标准

1. **视觉与交互体验提升**：
   - 连接档案卡片关联条目以结构化行展示，无 `<ElTag>` 内嵌按钮错行问题；支持按“全部 / 需处理 / 未被引用”快速筛选；
   - 关联处理弹窗具备清晰的诊断摘要卡、CLI 登记/实际认证方式对比、统一表单与影响提示；
   - `ConnectionBindingPanel` 在异常态呈现清晰告警样式，正常态与紧凑态层次分明；
   - CLI Profiles 页首屏空间更紧凑，支持快捷复制目录与轻量筛选，卡片分层清晰、边界分明、跨页定位高亮醒目，模型命令弹窗复制有即时视觉反馈；
   - 全局配置页与所有二级页面视觉节奏、明暗主题对比度与反馈一致。
2. **规范与契约零回归**：
   - 严格遵守 `.trellis/spec/frontend/`（Vue 3 Composition API、Element Plus 边界、36px/32px 点击目标、按钮语义色不由裸类覆盖、键盘焦点与输入法 Esc 保护）；
   - 所有既有前端单元测试、`style.test.ts`、`element-plus-layout.test.ts`、`typecheck` 与新增组件/交互测试全部通过。
3. **多视口与明暗主题实际走查**：
   - 使用 `npm run dev:frontend` 配合 `?preview=default|references|error|onboarding`（浅色与暗色）在 `900×620` 桌面窗口与 `<620px` 窄窗口下实际预览，验证至少 6 张连接档案卡片、长引用、无页面横向溢出、弹窗正文可滚动且按钮可达。
