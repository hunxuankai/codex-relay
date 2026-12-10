# CLI Profile 凭据与认证方式

## 1. 范围/触发条件

CLI Profile 扫描、模型投影、模型候选与显式模型获取、Key 状态/编辑/转换、连接档案关联与同步、动态备份和恢复适用。
只扫描 `AppPaths.codex_home` 根目录安全的 `<name>.config.toml`，不跟随链接或 reparse point。
解析用户默认配置与 Profile 字段级叠加，不代表项目、CLI 参数或受管策略的最终解析。
共享绑定的其他契约见[连接档案与 CLI Profiles](../project/connection-cli-profiles.md)。

## 2. 签名

| 命令 | 请求 | 响应 |
| --- | --- | --- |
| `list_cli_profiles` | 无 | `CliProfileList`，安全目录/列表/`pendingWrite` |
| `prepare_profile_key_edit` | `profileName, authMode?: envKey \| bearerToken` | `ProfileKeyEdit`，目标、单次 token、`canKeepCurrentKey`、`createsLocalProvider`、`isolatesVariable`、Key ID/名称选项 |
| `save_profile_key` | `input: { profileName, token, newKey }` | `{ authMode, windowsNotified }` |
| `keep_profile_key` | `profileName, token` | 同上，后端读取当前 Key |
| `apply_profile_provider_key` | `input: { profileName, token, apiKeyId }` | 同上，后端读取所选命名 Key |
| `open_profile_environment_settings` | 无 | 仅打开 Windows 编辑器 |
| `update_cli_profile_model_options` | `profileName, modelId, action, expectedFiles` | 更新当前 Profile owner 的安全模型 ID 候选 |
| `fetch_cli_profile_models` | `profileName, useProxy, expectedFiles` | 显式获取并保存当前 binding 的候选模型 ID |

`keyStatus` 公共字段：`authMode, presence, matchedKeyName, inherited, shadowedToken, restriction, sharedWith`。
只有 env 模式返回 `user, relayProcess`，并保留 `matchedUserKeyName` 用户范围名称字段。Token 不回传值或值指纹。

## 3. 契约

- `env_key` 存变量名，`experimental_bearer_token` 存直接 Token。双字段有效方式是 env；缺失环境值不回退 Token。
  错误类型不能回退。空 Token 显示未设置；不合法内容不能被作为有效新 Key 沿用。
- 两种方式均只管理已支持的自定义 Responses Provider。其他主认证、认证 Header、受管或不确定组合继续安全只读。
- 普通 CLI Profile 新建默认 Token，用户可选 env；连接关联显式保存认证方式，档案是共享 Key 权威来源。
  已关联入口始终 `connectionManaged`，独立 prepare/save 不得绕过档案。偏好损坏不得降级成未关联可编辑。
- CLI 关联表单未编辑时以 `keyStatus.authMode`（实际扫描结果）回填，缺失才使用 `binding.authMode`，两者均缺失才默认 Token；
  旧绑定不能覆盖已识别的实际方式。扫描或关联刷新不得清空 `dirty` 或覆盖草稿，只有目标/关联类型切换才重新初始化。
  读取不触发认证转换或存储修复，显式保存仍经过后端指纹与冲突保护；全局关联不提交 CLI 方式。
- 普通列表只显示安全名称、主机、状态与变量名。未关联入口只在默认层同 ID 供应商中按实际值精确匹配命名 Key；
  关联入口按档案引用并核对实际凭据。来源不可读或不匹配返回无名称，不猜当前选择/其他终端/`auth.json`。
- Profile 模型列表字段只投影 `model` 和 `modelSource`：Profile 值优先，其次全局默认；值先经过 `safe_log::redact` 检查，疑似秘密时不回传原文。模型投影不代表项目层、命令行覆盖或 managed requirements 下的最终运行模型。
- 有效模型包含当前配置的 Token 或已读取的用户 Key 时，返回 `model: null` 与 `modelSource: unavailable`。手动添加的候选和远端返回的候选若包含当前绑定 Key，分别返回 `INVALID_MODEL_ID` 和 `MODEL_LIST_MODEL_ID_INVALID`。错误消息仅使用稳定文本。
- CLI 模型候选只持久化 ID、来源和获取时间。手动候选可属于未关联 Profile；自动获取只接受已关联 Profile 名，使用后端解析的 binding URL/Key，不从前端获取 Key，也不读取未关联 Profile 的 Token、Windows 用户变量或其他终端环境。
- `/models` 请求仅由用户点击触发；默认直连，代理需用户显式勾选且应用设置已启用。采用无重定向、有界请求与响应，不把 Authorization、请求/响应正文、Key 或底层 URL/网络错误写入 DTO、日志、事务候选或剪贴板。
- 发送请求前后都核验 Profile 文件、binding 和实际认证；envKey 还必须核验用户范围变量值与当前命名 Key 匹配并拒绝同名系统变量。来源在网络期间变化时拒绝写回。
- 复制 `-m` 命令只含已校验模型 ID 与 Profile 名，不修改 Profile 配置、不执行 Codex；用户环境变量值、Token 或 API Key 不得进入剪贴板。
- 五分钟单次编辑 token 绑定 Profile、模式、Provider、目录配置指纹、目标文件/凭据基线和展示过的 Key ID。
  命名来源在保存前、提交前及写后核对；切换重新准备租约并清空输入，只有显式保存才写。
- 新 Key 非空，无首尾空白和控制字符，最多 4096 UTF-8 字节。手输仅在专用输入与提交短暂存在，取消、切换、提交和卸载清空。
  保留当前值只能读取后端确定的 Token 或普通用户变量；不读取其他终端、进程变量或系统秘密。后端租约不缓存旧明文。
- 独立 env 修改只更新指定专用用户变量，沿用 KTM 事务。共享或继承 env 编辑为当前 Profile 建立专用变量，原共享值不变。
  通用/系统同名/特殊类型变量不直接覆盖，但用户可显式改用 Token 并输入或选择新 Key。
- Token 修改只更新当前 Profile 字段。切换需要消除相反字段：默认层旧字段无法通过删除本地字段屏蔽时，生成无冲突的局部 Provider，
  复制当前有效选项、移除两种认证字段、写入目标方式并修改当前 Profile 路由；显示独立快照影响，不修改默认配置和其他入口。
- `profile_auth` 统一 Key 校验、局部渲染和专用变量选择。变量优先 `RELAY_PROFILE_<名称哈希前20位>_API_KEY`；被占用则可用同前缀加八位大写十六进制后缀，
  不能覆盖退役或外部值。新目标提交时再次检查共享/系统同名/原值基线。
- 改用 Token 保留旧变量且停止同步它；Token 的完整性与同步不再依赖旧环境。切回 env 重新选定可写目标，不自动删除旧变量或 Provider。
- 文件及模式转换使用 `TransactionService::execute_coordinated_with_preflight`：共享锁内预检，写入前再预检，快照、临时解析、原子替换、写后业务验证和可验证补偿。
  纯 env 旧路径也在共享锁内再次拒绝新增绑定。Token-only 不启动环境事务或广播环境刷新。env 仍用 KTM，不用 `setx` 降级。
- Token 目标及其 `profiles.json`/TOML 快照属于秘密文件；元数据、列表、IPC、日志、Debug 和启动命令不含秘密。
  `safe_log` 覆盖 Token 字段的 TOML 赋值、JSON 与流式切分；解析错误不得把源行原样公开。
- 配置内 Token 保存提示原终端重新启动 Codex；env 保存提示刷新终端环境。`windowsNotified` 只代表广播结果，不代表终端已更新。
  两者均不声称运行中会话热更新、联网有效或远端吊销。

## 4. 验证与错误矩阵

| 条件 | 结果 |
| --- | --- |
| 已关联，或 prepare 后新建关联 | `PROFILE_CONNECTION_MANAGED`，不允许独立写入 |
| 偏好损坏/未知模式/错误字段类型 | 安全错误，保留原件 |
| env 双字段且变量缺失 | 显示 env 未检测到及遮蔽提示，不显示 Token 已生效 |
| CLI 实际方式与历史绑定不同，表单未编辑 | 按实际方式回填；已编辑则保留草稿，不自动写入 |
| 原方式/目录/目标变量基线漂移 | `PROFILE_KEY_CONFLICT` / `EXTERNAL_MODIFICATION_CONFLICT`，不覆盖 |
| Key 来源删除/改名/替换 | `PROFILE_PROVIDER_KEY_UNAVAILABLE` |
| 当前 Key 无法确定 | `PROFILE_CURRENT_KEY_UNAVAILABLE`，选择/输入来源 |
| token 过期/重复或 Profile 不匹配 | `PROFILE_KEY_EDIT_EXPIRED` |
| 文件事务失败且原态验证恢复 | `TRANSACTION_FAILED_ROLLED_BACK` |
| 纯环境写失败但原态可验证 | `PROFILE_KEY_WRITE_FAILED` 或具体冲突错误 |
| 无法验证全部恢复/marker 清理 | `ROLLBACK_INCOMPLETE`，保留待核对标记与备份 |
| Token 保存且 windowsNotified=false | 正常成功，不显示系统刷新失败 |

## 5. 良好/基线/错误用例

- 良好：同一档案分别关联 Token 和 env Profile，改 Key 后各更新自己的来源，认证方式保持。
- 良好：默认 Provider 继承 env，当前入口切 Token 后创建局部路由，其他入口继续读取原变量。
- 基线：缺少密钥库不创建或修复，列表只展示未匹配名称；输入新 Key 仍可保存。
- 错误：双字段把 Token 显示为生效、修改默认共享 Token、Token 快照恢复时覆盖退役变量、前端读取旧值再拼命令。

## 6. 必需测试与断言点

- `cli_profile_service_tests`：列表模式/双字段/作用域/名称不泄密、普通编辑、继承双向隔离、单次租约、来源变化、Token 部分写回滚。
- `connection_service_tests`：混合同步、关联保护、旧变量外部改动后切回 env 使用新目标、Token/env 快照恢复及未知外部值拒绝覆盖。
- `provider_preference_service`：v5 无 authMode 只读解释为 env，显式 v6 模式持久化，历史版本/未知版本门禁。
- `connection_service_tests`：CLI Profile 创建默认 Token、env 可选、可选模型校验与显式认证方式。
- Vue/typed IPC：模式展示、目标说明、切换清空草稿、显式保存沿用当前 Key、取消/卸载/晚响应不写，创建和关联请求携带认证方式。
- `ConnectionBindingPanel.test.ts` / `CliProfilesView.test.ts`：双向方式不一致时实际扫描优先、缺失回退、扫描晚到更新、
  后台刷新保留未保存草稿、显式保存携带选择、失败保留草稿、目标重置和全局关联不携带认证方式。
- `safe_log`、事务故障注入、`path_safety` 与直接消费者回归；Windows 原生测试仅用随机隔离子键。
- 模型候选 HTTP 测试使用本地假服务器和 `test-key-*-not-real`，验证 Header 到达模拟上游，同时 DTO、日志/错误、偏好序列化和 clipboard 不含该 Key 或响应正文。
- `cli_profile_contract` 为显式 ignored 集成：必须指定 `CODEX_RELAY_PROFILE_CONTRACT_EXE`，临时 Home/隔离环境与本地 Mock，
  验证相同进程环境两次启动读取不同 Token，清理实际路径。不得借用真实配置或凭据。

## 7. 错误与正确做法

错误：Token 切换只新增字段而保留默认层 `env_key`，或用户看到 Token 保存后仍要求重开终端。

正确：按有效配置与来源决定局部 Provider，移除相反认证后写后验证目标模式；成功提示按实际 authMode 区分。

错误：通过 Key 管理器向普通列表回传旧 Token，或按 Providers 当前选中项推测 Profile Key。

正确：前端仅提交新输入或 ID，后端精确解析真实目标值；已关联条目由档案引用同步。

错误：用历史 `binding.authMode` 覆盖当前扫描方式，或把扫描方式变更和目标切换放进同一清空草稿的 watcher。

正确：未编辑时按 `实际方式 ?? 绑定方式 ?? 'bearerToken'` 回填，目标身份变化与扫描刷新分别处理，刷新保留已编辑草稿。
