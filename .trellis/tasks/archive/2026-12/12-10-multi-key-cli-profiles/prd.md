# 多 Key 并行 CLI Profiles 批量创建、删除与模型分组按 Key 展开

## 背景与目标

用户希望通过 `codex -p <name>` 在多个终端同时使用同一个供应商（连接档案）下的不同 API Key，彼此独立运行且不影响全局配置。

当前存在两个体验缺口：
1. 「CLI Profiles → 已配置 Profiles」仅支持扫描和修改已有 `*.config.toml`，无法直接在软件内从连接档案批量创建或删除 CLI Profile，且「连接档案」页缺少直达创建入口。
2. 「模型发现与批量分组」按相同模型集合归组后，每组仅允许选择 1 把 Key 生成 1 个 Profile；同一供应商的多把 Key 若可用模型集合一致，无法一次为多把 Key 分别生成独立的 `codex -p xxx`。

本任务围绕以上缺口补齐完整的多 Key 并行 CLI Profile 生命周期体验。

## 需求

### 1. 从连接档案批量创建 CLI Profiles
- 在「CLI Profiles」页签顶部与空状态提供「新建 CLI Profiles」弹窗入口；在「连接档案」每张卡片提供「创建 CLI Profiles」快捷入口，点击后跳转至「CLI Profiles」并自动打开创建弹窗且预选该档案。
- 弹窗内选择「连接档案」和「Base URL」（单地址自动预选）、统一认证方式（默认「配置内 Token」，可选「Windows 用户环境变量」）以及可选默认模型（留空则不固定模型）。
- 展示档案下全部 Key，支持多选（含全选/取消全选），每勾选 1 把 Key 生成 1 个独立的 `<name>.config.toml`，并自动生成合法、不重名的默认 Profile 名称（支持用户自由修改）及实时预览启动命令 `codex -p <name>`。
- 重名覆盖策略（用户已确认）：
  - 默认阻止与已有 `*.config.toml` 重名；
  - 当名称与磁盘已有 Profile（受管或未受管）同名时，支持在对应条目显式勾选「确认覆盖已有 Profile」后执行事务性更新（先完整备份原文件，使用 `toml_edit` 保留未知字段）；
  - 与已有 Profile 仅 ASCII 大小写不同时阻止覆盖，并提示一键改用原名称后勾选覆盖或改名；
  - 同批次重名或非法名称直接拦截。

### 2. 删除 CLI Profile
- 在「已配置 Profiles」列表卡片上提供「删除」操作，通过共享 `ConfirmDialog` 二次确认。
- 确认删除后，在单次协调事务中：先备份原 `<name>.config.toml` 与四文件到事务备份，再原子删除 `<name>.config.toml`，并同步清理 `provider-preferences.json` 中该 Profile 对应的 `cli_bindings` 和 `model_groups` 记录（从而释放连接档案/Key/URL 引用）。
- 不自动删除连接档案中的 Key 或 Windows 用户环境变量，确认文案中明确告知；删除前创建的备份可通过「备份恢复」完整还原。

### 3. 模型发现与批量分组按 Key 展开并行
- 保留每组默认 1 条草稿的既有交互；当同一模型组包含 2 把及以上 Key 时，支持一键「按 Key 拆分并行」将组内每把 Key 展开为独立 Profile 草稿（并支持单行新增/移除或收起为单 Profile）。
- 后端 `GroupLaunchService::prepare` 允许同一 `groupId` 在一次提交中包含多条不同 `keyId` 的 `ModelGroupChoice`，同时禁止同一 `(groupId, keyId)` 重复及批内 `profileName` 大小写不敏感重名。
- 批量应用后在单次协调事务内生成全部独立 `*.config.toml`，并在「已应用分组」与「已配置 Profiles」中均可独立展示与一键复制启动命令。

## 约束与安全边界

- 严禁读取、写入或删除真实 `%USERPROFILE%\.codex` 与 `%LOCALAPPDATA%\CodexRelay`。
- 前端仅传递 `connectionId`、`baseUrlId`、`apiKeyId`，绝不传输或暴露明文 API Key。
- 所有写入和删除必须经过 `TransactionService::execute_coordinated`，包含共享写锁、四文件指纹、动态 `profiles.json` 备份、临时解析/原子替换、写后验证与可验证回滚。
- 仅扫描和操作的 `<name>.config.toml` 必须经过 `valid_profile_name` 与路径防符号链接/重解析点校验。
- UI 遵守 Vue 3 `<script setup>` + Element Plus 边界规范（`ElDialog` 禁用遮罩点击关闭、busy 禁关、关闭恢复焦点，语义色由 Element Plus `type/plain` 管理）。

## 验收标准

- [ ] 后端新增 `create_cli_profiles` 与 `delete_cli_profile` 业务能力及 Tauri IPC 命令，全程走 `TransactionService::execute_coordinated`，含备份、冲突检查、原子写删、写后验证与回滚测试。
- [ ] 后端 `GroupLaunchService::prepare` 支持同组不同 Key 生成多 Profile，并拒绝同 `(groupId, keyId)` 重复或重名冲突，具备完整单测与事务测试。
- [ ] 「CLI Profiles」支持弹窗从连接档案单选/多选 Key 批量创建 Profile（支持显式勾选覆盖已有、大小写冲突提示、可选默认模型与认证方式），并支持二次确认删除 Profile。
- [ ] 「连接档案」卡片支持「创建 CLI Profiles」直达创建流程并预选对应档案。
- [ ] 「模型发现与批量分组」在多 Key 同组时支持按 Key 拆分并行生成多个独立 Profile，且原有单选流程与冲突校验全部保留。
- [ ] `mockTauriPreview.ts` 同步支持新增命令，相关前端/后端验证全部通过并更新对应规范。
