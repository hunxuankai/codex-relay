# 下线 CLI Profiles 模型发现与批量分组

## 目标

从 CLI Profiles 下线“模型发现与批量分组”能力。用户选择方案 A：移除页面、IPC 和发现/分组服务，保留现有独立 Profile 文件、连接档案与 Key，以及偏好文件中的既有 `modelGroups` 快照；普通 CLI Profile 管理继续可用。

## 已确认需求与约束

- 移除 CLI Profiles 页签、模型发现面板、进入该面板的空状态入口，以及仅供模型发现使用的代理参数。
- 移除对应前端组件、composable、DTO、typed Tauri service、Tauri commands、AppState 服务和 Rust 网络发现/分组服务。
- 普通 Profile 扫描、创建（包括已有的按连接档案多 Key 批量创建和可选默认模型）、认证编辑、连接关联、删除和启动命令复制保持可用。
- 现有 `provider-preferences.json` v6 `connections.modelGroups` 快照保留为旧数据：读取与普通写入必须保留字段；启动时不迁移或清理。Profile、连接档案或 Provider 的显式删除事务会删除其所属关联快照。
- 旧快照不再展示，也不再驱动新 Profile 写入或模型发现/分组行为。已有 `.config.toml` 文件不改写。
- 历史备份里的 `apply_cli_model_groups` 操作标签继续可读。
- 所有 Rust 测试仅使用临时目录/`AppPaths::for_test`；不访问真实用户 Codex 或 Relay 数据。

## 可观察行为切片与测试边界

1. **CLI Profiles 主页面**：挂载 `CliProfilesView`，不论列表有无 Profile，都只显示 Profile 管理与普通“从连接档案批量新建 Profile”操作，不显示发现/分组入口。测试 mock `src/services/tauri.ts`，不挂载模型发现组件或网络。
2. **普通 Profile 创建**：调用现有 `create_cli_profiles` 服务创建含可选模型的 Profile，合法模型继续写入；不安全模型返回 `INVALID_MODEL_ID` 且受管文件不变。使用 `ConnectionService`、临时 AppPaths 和测试环境，不 mock 核心写入边界。
3. **旧快照兼容**：解析并序列化带 `connections.modelGroups` 的 v6 偏好后，快照字段保持相同；启动和无关保存不自动清理它。通过偏好服务的真实 serde 边界测试，不连接网络或系统用户目录。

## 验收标准

- [x] 页面不再出现“模型发现与批量分组”标签、面板或跳转入口；Profile 列表、空状态创建、普通 Profile 管理继续可用。
- [x] 前端不再定义或调用发现/分组 IPC；Tauri 注册表和 AppState 不再暴露发现/分组服务。
- [x] Rust 不再包含 Models 网络枚举、分组计划/应用服务及其专用命令；普通 CLI Profile 的模型 ID 校验保留。
- [x] v6 旧 `modelGroups` 快照经正常解析/序列化仍可保留，且不再自动用于写入 Profile；显式删除操作仍按既有引用清理规则工作。
- [x] 更新产品契约、架构、后端边界、事务安全和连接档案规范，明确该能力已下线及快照兼容边界。
- [x] 本次相关前端测试、类型检查、Rust 测试/编译、格式和差异检查通过。

## 范围外

- 不删除用户现有 `*.config.toml` Profile、连接档案、命名 Key 或备份。
- 不重写或自动升级用户的 `provider-preferences.json`，不清理未关联的历史快照。
- 不移除普通 Profile 可选默认模型、连接档案批量创建、Key 管理、全局配置关联、Provider 模型目录或可用性测试。
- 不改写归档任务和历史会话记录。

## 说明

本任务跨 Vue、Tauri IPC、Rust core 和持久化兼容边界，需保留 `design.md` 与 `implement.md`。



