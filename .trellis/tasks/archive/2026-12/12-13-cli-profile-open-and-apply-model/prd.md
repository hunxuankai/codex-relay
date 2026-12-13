# CLI Profiles 记事本打开配置与一键应用模型

## 目标

1. 在 CLI Profiles 页面中，允许用户直接点击用 Windows 记事本打开指定 Profile 的 `<name>.config.toml` 配置文件进行编辑。
2. 在 CLI Profile 模型命令弹窗中，允许用户获取到（或手动添加）候选模型后，一键将目标模型应用到当前 Profile 的 `<name>.config.toml` 作为默认模型。

## 需求

### 1. 用记事本打开 CLI Profile 配置文件
- 每个有效 CLI Profile 卡片提供「打开配置」操作按钮。
- 前端只向后端传递 `profileName`，不拼接、不传递也不回显绝对路径或文件内容。
- 后端严格校验 Profile 名称（`valid_profile_name`）、`codex_home` 及祖先目录非符号链接/重解析点、目标文件为规范化目录内的普通文件且文件名精确匹配 `<name>.config.toml`，然后仅以该规范化路径作为单个参数启动 `notepad.exe`。
- 配置文件存在语法错误（如 TOML 无法解析）但文件名合法时仍允许打开以便用户手动修复；文件名非法、存在路径穿越、符号链接/目录联接或文件缺失时拒绝并返回稳定安全错误码。

### 2. 模型命令弹窗一键应用模型到当前 Profile 配置
- 模型命令弹窗（`CliProfileModelDialog`）中，每个候选模型行提供一键「应用到配置」按钮（覆盖自动获取与手动添加的模型候选）。
- 后端通过 `TransactionService::execute_coordinated_with_preflight` 以协调事务写入目标 `<name>.config.toml`：
  - 校验 Profile 名称、模型 ID（`valid_model_id` 且不含已知凭据）、四文件指纹基线与目标 Profile 原始内容；
  - 使用 `toml_edit` 仅局部更新顶层 `model` 字段，完整保留注释、未知字段、供应商配置和认证信息；
  - 写入前纳入动态 `profiles.json` 事务备份，写后验证 `model` 字段与文件可解析性，失败按原字节完整回滚；
  - 若目标 Profile 已绑定连接档案且写入前 `profile_sha256` 与原文件匹配，则在同事务中基于磁盘原始偏好同步更新 `cli_bindings[profile].profile_sha256`（不落盘内存补全的旧 Provider 投影），避免产生误报漂移；若原本已漂移则保持原 `profile_sha256` 不变，不掩盖外部修改；
  - 写入命令持有 `begin_application_write` 守卫并在成功后广播安全刷新事件。
- 应用成功后前端刷新连接目录与 CLI Profiles 列表，弹窗内当前默认模型即时更新为已应用模型（来源为 `profile`），并展示清晰成功反馈。

## 验收标准

- [x] `CliProfileService::resolve_profile_file` 与 `open_cli_profile_file` 命令拒绝路径穿越、非法名称、缺失文件、大小写不匹配与符号链接/非普通文件，错误响应不泄露绝对路径或凭据；`notepad.exe` 仅接收单个规范化路径参数。
- [x] `ConnectionService::apply_cli_profile_model` 与 `apply_cli_profile_model` 命令经由 `TransactionService` 与 `toml_edit` 更新顶层 `model`，保留未知内容，创建可恢复备份，写后验证并在失败时完整回滚；已绑定且未漂移 Profile 同步更新 `profile_sha256`，已漂移 Profile 不伪造匹配状态，旧版 Provider 投影不被误写盘。
- [x] 前端 `CliProfileList`、`CliProfileModelDialog`、`CliProfilesView`、`useCliProfiles` 与 `src/services/tauri.ts` 完整接入两个能力，具备 busy 防重、错误与成功反馈、预览 mock 支持。
- [x] 相关 Rust 与前端自动化测试覆盖正常、边界和失败路径，且路径安全测试验证未触及真实 `%USERPROFILE%\.codex` 与 `%LOCALAPPDATA%\CodexRelay`。
- [x] 对应项目规范 `.trellis/spec/project/connection-cli-profiles.md` 已同步更新。
