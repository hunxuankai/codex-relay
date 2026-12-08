# 实施计划：Codex Relay 桌面端 UI/UX 系统重构

## 阶段规划、完成标准与耗时预估

预计总耗时约 60–90 分钟，按 5 个可独立运行、可验收的阶段依次推进：

| 阶段 | 内容 | 完成标准 | 预估耗时 |
|---|---|---|---|
| **阶段 1：设计系统与安全预览基座** | 升级 `src/style.css` 变量与排版/响应式规则；新增 `AppIcon.vue`、`src/utils/formatters.ts` 与隔离的 `src/preview/mockTauriPreview.ts`；重构 `App.vue`、`AppSidebar.vue`、`AppStatusBar.vue` 及三大通知/横幅组件；修复 `ConfirmDialog` 定时器清理与 busy 守卫。 | 应用可运行；侧边栏在 900×620 / 720×520 / 600px 无溢出无堆叠；`typecheck` 与壳层测试通过。 | ~15 分钟 |
| **阶段 2：核心主流程（全局配置 + 连接档案）** | 全面重构 `ProvidersView.vue`、`ProviderList.vue`、`ProviderStatus.vue`、`ProviderEndpointControls.vue`、`ProviderCredentialControls.vue`、`ProviderPreferenceControls.vue`、`ProviderEditor.vue`、URL/Key/Import 管理对话框、`ProviderAvailabilityPanel.vue`、`ProviderAvailabilityTraceDialog.vue`；重构 `ConnectionsView.vue`、`ConnectionCreateForm.vue`、`ConnectionBindingPanel.vue`。 | 900×620 首屏呈现核心切换控件；6+ 连接档案多列展示无裁切无内部滚动；实时在 Chrome 观察首轮效果并修正。 | ~25 分钟 |
| **阶段 3：CLI Profiles、模型分组与首次引导** | 重构 `CliProfilesView.vue`（引入“已配置 Profiles / 模型发现与分组”清晰切换）、`CliProfileList.vue`、`ModelDiscoveryPanel.vue`、`ModelGroupCard.vue`、`SavedModelGroupCard.vue`、`ProfileKeyDialog.vue`、`ProfileAuthModeSelect.vue` 及 `OnboardingView.vue`。 | CLI Profiles 首屏直接可见已有配置与一键复制；模型分组流程清晰；首次引导清楚传达产品概念。 | ~15 分钟 |
| **阶段 4：自检、备份恢复、设置更新与关于** | 重构 `HealthStatus.vue`、`BackupsView.vue`、`BackupCard.vue`、`UnavailableBackupList.vue`、`SettingsView.vue`、`ProxySettingsPanel.vue`、`ProxyDiscoveryDialog.vue`、`UpdatePanel.vue`、`AboutView.vue`。 | 全部 7 个页面视觉与交互风格完全统一；时间/操作名人性化；设置页有未保存提示；更新/代理文案准确。 | ~15 分钟 |
| **阶段 5：系统视觉复查、迭代修正与全量验收** | Chrome 实测全部矩阵（900×620 / 720×520 / 1280×800 / 600×700；浅色 & 深色；默认 / 引导 / 空状态 / 错误态；6+ 档案卡片；键盘与对话框焦点）；截图前后对比并执行至少一轮“观察—修正—复查”；运行全量门禁与安全审计；更新规范与提交推送。 | 零横向溢出、零裁切遮挡；全部测试、类型检查、前端构建与必要全量检查通过；证据完整记录。 | ~15 分钟 |

## 验证命令与范围（遵循 `.trellis/spec/testing/verification.md`）

本次改动范围覆盖主应用几乎全部前端页面、共享组件、全局样式与壳层布局，属于“跨多个模块的大范围重构”，最终阶段触发**全量前端 + 完整门禁**验证：
1. 阶段内快速反馈：
   - `npm run typecheck`
   - `npx vitest run <受影响测试文件>`
2. 最终完整验收：
   - `npm run typecheck`
   - `npm run test`（如遇本机内存争用，按 `verification.md` 记录原因并串行核验）
   - `npm run build:frontend`（验证生产包构建成功且隔离预览代码未泄漏）
   - `npm run test:trellis`
   - `npm run check:rust`（若未改 Rust 但因大范围重构触发全量门禁，执行 `npm run check` 或按 `verification.md` 完整覆盖）
   - 安全审计：`git status --short --ignored`、高置信度密钥扫描、`git diff --check`。
   - 浏览器实测与截图对比：`dev-data/ui-audit/before/` vs `dev-data/ui-audit/after/`。

## 风险与回滚点

- 风险 1：重构 `App.vue` 导航结构后，既有 `App.test.ts` / `style.test.ts` / `element-plus-layout.test.ts` 的旧结构断言需要同步更新。应对：逐项核对每条断言的业务/安全意图，100% 保留安全与密度断言，仅更新旧 DOM/CSS 结构匹配。
- 风险 2：`Element Plus` 暗色模式与禁用态可读性容易出现对比度退化。应对：在 Chrome 中同时截屏审查浅色与深色主题，保留 `style.test.ts` 的零直接颜色覆盖校验。
- 回滚策略：所有改动局限于前端 `src/` 与 Trellis 文档，不触及 Rust 事务、配置文件格式或真实用户目录；随时可通过 git 精确回退。

## 实际执行与验证证据（2026-12-09）

### 自动化门禁（全量通过）
- `npm run test:trellis`：通过（8 tests OK）
- `npm run typecheck`：`vue-tsc --noEmit -p tsconfig.app.json` 通过（0 errors）
- `npm run test`：通过（65 test files / 365 tests passed，含新增 `src/utils/formatters.test.ts`）
- `npm run typecheck:release-console && npm run test:release-console`：通过（17 test files / 107 tests passed）
- `npm run check:rust`（`check:rust:deps` + `cargo fmt --check` + `cargo clippy --workspace --all-targets --all-features -- -D warnings` + `cargo test --workspace`）：全部通过（core 267 + lib 45 + 集成测试含 `path_safety` 3、`provider_workflow` 6、`connection_workflow` 4、`model_discovery` 4 + release-console 全部通过，0 failed）
- `npm run build:frontend`：通过（`dist/index.html` 0.45 kB，`assets/index-CjP5RavT.css` 160.74 kB，`assets/index-DDHUsDGh.js` 571.05 kB；确认 `mockTauriPreview` 与 `test-key-main-a1-not-real` 已完全从生产包 tree-shake 剥离）
- 安全扫描与差异检查：`git diff --check` 无错误；高置信度密钥正则扫描仅命中既有测试假密钥 `test-key-release-not-real`。

### 浏览器可视化走查与“观察—修正—复查”记录（Chrome `use_browser`，`npm run dev:frontend` + `?preview` 安全隔离 mock）
- **改造前基线截图**（`dev-data/ui-audit/before/`）：`providers-900x620.png`、`connections-900x620.png`、`cli-profiles-900x620.png`、`health-900x620.png`、`backups-900x620.png`、`settings-900x620.png`、`providers-720x520.png`、`onboarding-900x620.png`。
- **首轮观察发现并已修正的真实缺陷**：
  1. `720×520` 下 `.providers-view` 单列切换时因 `flex: 1 1 auto` + `grid-template-rows: auto` 导致列表区与详情区重叠 → 改为 `display: flex; flex-direction: column; flex: 0 0 auto` 彻底解决。
  2. `AboutView` 等文档型页面因 `.app-content > * { flex: 1 1 auto; min-height: 0 }` 导致卡片被压缩成窄条并在内部出现滚动条 → 仅对 `.providers-view` 保持内部双栏撑满，其余视图改为 `flex: 0 0 auto` + `grid-auto-rows: max-content`。
  3. `ProviderBaseUrlManagerDialog` / `ProviderApiKeyManagerDialog` 因父级 `v-if` 卸载导致关闭后未恢复原焦点，且新增按钮被拉满整行 → 补充 `onBeforeUnmount` 焦点恢复与 `justify-self: start`，复查确认按 Escape 关闭后焦点准确回到 `管理 API Key`。
  4. 深色模式分段控件选中态对比度优化为 `#2563eb` 底白字；移除 `ElButton` 装饰类上的直接颜色/背景覆盖并通过 `style.test.ts` 校验。
- **复查截图与 DOM 几何断言**（`dev-data/ui-audit/after/`）：
  - `900×620` 浅色全部 7 个页面 + 深色复查 + 空状态 + 首次引导 + 错误/更新双横幅态 + API Key 管理器弹窗 + CLI 模型发现页签；
  - `720×520` 最小窗口、`1280×800` 大窗口、`560×700` 窄视口；
  - 连接档案 6 张卡片几何检查：`{"viewport":"900x620","pageOverflowX":false,"cardCount":6,"anyCardInternalScroll":false,"minCardHeight":254}`。

### 未验证项与已知边界（如实保留）
- 浏览器 `?preview` mock 仅验证纯前端布局、主题、键盘焦点与前端交互；未在本轮启动真实 Windows Tauri 桌面进程验证系统托盘、单实例唤醒、Windows 原生记事本打开、Windows 环境变量广播、UAC 或 NSIS 安装/升级行为。

