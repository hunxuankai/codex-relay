# 设计：下线 CLI Profiles 模型发现与批量分组

## 方案

在既有 CLI Profiles 工作区中移除发现页签、发现面板和分组操作，并删去仅服务于这些操作的前端状态、Tauri IPC 和 Rust 服务。页面收敛为单一 Profile 列表工作区，连接档案批量创建和 Profile 认证/关联管理保持原有路径。

## 前端边界

- `CliProfilesView.vue` 不再持有页签状态、不加载 `ModelDiscoveryPanel`，也不接收仅供发现请求使用的 `networkProxyEnabled`。
- 空状态仍提供连接档案批量创建；删除进入发现页的按钮。
- 删除 `ModelDiscoveryPanel`、模型组卡片、`useModelGroups` 及其专用 TypeScript DTO/测试。
- `src/services/tauri.ts` 和开发预览 mock 删除发现/分组命令；预览保留 Profile、连接档案和普通创建数据。
- `App.vue` 移除传给 CLI Profiles 页面且不再使用的代理 prop；Provider 可用性测试的代理设置不变。

## Tauri 与 Rust 边界

- 删除 `model_group_commands` 模块及 handler 注册，移除 `AppState` 中发现与分组服务的字段和构造。
- 删除 `model_discovery_service`、`group_launch_service`、相关 DTO 与专用测试，以及只服务发现请求的 `model_http::fetch_models` 网络实现。
- `create_cli_profiles` 仍接受可选默认模型。将其安全 ID 校验留在普通 Profile 创建所拥有的服务边界，继续拒绝空值、前导 `-`、非允许字符、超长和脱敏器命中的值。
- 删除 `connection_state` 从旧分组快照推导新 Profile 初始模型的隐式行为。用户在普通创建表单显式指定的模型仍照常生效。
- 保留 `ConnectionCatalog.model_groups` 与 `SavedModelGroup` 的 v6 序列化字段。它只作为旧数据载体；启动和一般保存不清理。现有 Profile/连接档案/Provider 的显式删除事务仍清理目标引用。
- 保留历史备份操作格式化映射，使旧备份继续显示可读名称。

## 数据和兼容性

不新增 schema 版本、不执行迁移、不扫描或删除用户 Profile 文件。偏好服务继续解析和序列化当前格式里的 `modelGroups`。已存在的 Profile 文件保持原字节；已有模型组快照不再显示或参与 Profile 生成。用户显式删除目标 Profile/连接档案/Provider 时，延续已有事务的引用清理、备份和回滚行为。

## 风险控制

删除发现 HTTP 客户端时，普通 Profile 创建仍依赖模型 ID 安全校验；需将校验留在仍在使用的服务中并覆盖拒绝用例。删除 `ModelGroups` DTO 时，不得删除 `connection.rs` 中用于旧快照解析的存储结构。Tauri `generate_handler!` 需由根 crate 编译验证，避免删模块后残留命令引用。

## 验证

使用 PRD 中三个行为切片：页面无发现入口且创建功能保留；合法模型仍能创建、不安全模型在临时目录中被拒绝；v6 `modelGroups` 快照经偏好解析/序列化保留。再运行受影响前端视图测试与类型检查、core Rust 测试、Tauri 根 crate 编译、Rust 格式和 `git diff --check`。
