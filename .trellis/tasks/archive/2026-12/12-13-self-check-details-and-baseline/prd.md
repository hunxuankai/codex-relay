# 自检详细信息与外部修改基线修复

## 背景与目标

当前「系统自检」页面中，每项检查只展示一条简短摘要（`HealthCheck.message`）。当检查项出现警告或错误时，用户无法判断具体哪个文件或配置项异常、原因是什么以及下一步应如何处理。同时，`SelfCheckService` 的外部修改基线仅在 `run_critical_checks()` 时写入，软件自身执行受管配置写入（如更新 CLI Profile 默认模型、切换或保存 Provider、变更连接档案、恢复备份）后未同步基线，导致软件自身修改被误报为「外部修改」警告；且真正发生外部修改后，用户没有明确的确认基线入口。

本任务目标：

1. 为系统自检的警告与错误项提供**安全、可定位、可操作**的详细信息、处理建议与就地快捷操作。
2. 在「系统自检」视图中将**错误与警告项置顶并直接展开详情**，同时保持正常项简洁紧凑。
3. 修复软件自身写入后的外部修改基线同步问题，消除应用内合法修改导致的误报；同时保留对真实外部修改的检测，并提供「确认并更新基线」手动确认能力。

## 需求

### R1 · 自检详情结构与安全脱敏契约

- `HealthCheck` 扩展可选的 `details`（字符串列表）、`suggestion`（处理建议）与 `actions`（类型化快捷操作列表），保持对既有 JSON 结构的向后兼容。
- 所有警告与错误检查项均补充具体原因明细与处理建议，覆盖：
  - **外部修改（`external-modification`）**：逐项列出发生内容变更、新增或移除的受管文件名（`config.toml`、`auth.json`、`providers.json`、`provider-preferences.json`）；纯修改时间变化且内容未变（存在状态与 SHA-256 均相同）不误报外部修改。
  - **Provider 配置（`provider-configs`）**：列出无效 Provider 的安全 ID 及具体字段校验问题（最多显示前 10 条并注明省略数量）。
  - **Codex 配置解析（`config-parse`）**：文件缺失或 TOML 解析失败时指出文件名与安全位置信息（如行号），绝不回显原始 TOML 行文本。
  - **当前 Provider / Base URL / 模型偏好 / API Key / 认证 / 密钥一致性**：指出当前 Provider ID、具体不匹配或缺失状态及处理建议。
  - **开机启动（`autostart`）**：明确列出「软件设置」与「Windows 实际状态」各自的值，或探测失败的稳定错误码。
  - **配置事务（`transaction-marker`）与配置备份（`backup-count`）**：说明异常文件/当前份数与上限及恢复建议。
  - **Codex CLI（`codex-cli`）**：说明未在 PATH 找到、超过 3 秒超时或安全失败原因（退出码/错误类型）。
  - **应用目录、目录读写与文件存在性检查**：说明具体不可读/不可写或尚未创建状态及处理建议。
- **安全红线**：自检报告（含 `details`、`suggestion`、`actions`）、事件与测试快照严禁包含真实或测试 API Key、Authorization/Bearer 值、`auth.json` / `providers.json` 原文、URL 凭据/查询密钥或原始 TOML 行文本；`external-modification` 不输出敏感文件字节长度变化，防止侧信道推断密钥长度。

### R2 · 外部修改基线同步与手动确认

- 首次 `run_critical_checks()` 记录初始基线；若基线已存在，重复调用 `run_critical_checks()`（例如主窗口稍后打开或重新挂载）不得静默覆盖既有基线。
- 软件自身发起并**成功完成**的受管配置写入（Provider 变更/切换、连接档案与 CLI Profile 变更、备份恢复等）在释放文件监控写入守卫前，按本次实际写入差异同步基线：
  - 本次应用写入修改的文件同步为写入后的新指纹，避免误报「外部修改」。
  - 本次应用写入未触及的文件保留原基线，不掩盖此前尚未确认的其他文件外部修改。
  - 备份恢复成功后同步全部四个受管文件的基线。
  - 写入失败、校验拒绝、外部修改冲突或回滚时，绝不更新基线。
- 点击「重新运行完整自检」只重新检测，不自动覆盖基线，确保真实外部修改警告不会被静默吞掉。
- 新增 `acknowledge_self_check_baseline` 命令：用户核对外部修改后点击「确认并更新基线」，后端显式将基线更新为当前受管文件指纹并立即重新运行扩展自检返回最新 `HealthReport`。

### R3 · 前端「系统自检」视图展示与快捷操作

- 「系统自检」列表按严重度排序：**错误（`error`）置顶 → 警告（`warning`）次之 → 正常（`normal`）在后**，同级别内保持原有顺序。
- 当存在错误或警告时，异常卡片分组置于上方并直接展开 `details` 明细列表、`suggestion` 处理建议和 `actions` 快捷按钮；正常项保留在下方紧凑网格中，布局不因卡片高度差异产生大片空白。
- 卡片快捷按钮按类型接入现有导航与动作：
  - `open-global-config` → 切换到「全局配置」
  - `open-backups` → 切换到「备份恢复」
  - `open-settings` → 切换到「设置与更新」
  - `open-config-directory` → 打开 Codex 配置目录
  - `acknowledge-external-modification` → 调用 `acknowledgeSelfCheckBaseline()` 更新基线并刷新自检状态（与重新自检共享防并发 `busy` 与请求序号防乱序机制）
- 保持原有从 `SelfCheckErrorBanner` 跳转到目标错误卡片的定位、滚动、聚焦与高亮能力，以及键盘导航、明暗主题和窄屏适配。
- 开发态预览 `src/preview/mockTauriPreview.ts` 同步支持 `acknowledge_self_check_baseline`。

## 约束

- 严禁触碰真实 `%USERPROFILE%\.codex` 与 `%LOCALAPPDATA%\CodexRelay`；所有后端与集成测试使用 `tempfile` / `AppPaths::for_test`。
- 不改变 `FileWatchService` 对 `WatchedFileKind::Profiles` 的外部变化感知能力。
- 不在自检中发起任何网络请求。

## 验收标准

- [x] AC1：`HealthCheck` 扩展 `details` / `suggestion` / `actions`（默认值向后兼容），全量异常/警告检查项输出准确、无秘密泄漏的详细信息与建议。
- [x] AC2：外部修改检查按文件逐条报告 `内容已变更` / `文件已新增` / `文件已移除`；仅修改时间变更而内容 SHA-256 未变时不误报。
- [x] AC3：应用内成功执行受管写入（覆盖 `apply_cli_profile_model`、Provider 变更/切换、连接档案保存、备份恢复）后，再运行扩展自检不误报「外部修改」；写入失败时不修改基线；应用内仅修改 `provider-preferences.json` 时不掩盖此前未确认的 `config.toml` 外部修改。
- [x] AC4：重复调用 `run_critical_checks()` 不会覆盖已建立的基线；调用 `acknowledge_self_check_baseline` 后更新基线并返回「外部修改」恢复正常的最新扩展自检报告。
- [x] AC5：`HealthStatus.vue` 将错误/警告项置顶并直接展开详情、建议与快捷操作按钮，正常项保持紧凑样式；`App.vue` 正确响应全部 5 类快捷操作并保留 `SelfCheckErrorBanner` 跳转定位。
- [x] AC6：所有涉及 `details` / 序列化报告的测试均断言不含任何 `test-key-*-not-real`、Bearer、认证原文或原始 TOML 行文本，且受影响范围 Rust/前端测试与类型/Clippy 检查通过。
