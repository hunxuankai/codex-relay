# 连接档案与 CLI Profiles 契约

## 1. 范围与触发条件

修改共享地址/密钥、全局配置绑定、原生 CLI Profile 或动态备份时适用。
界面区分“连接档案”“全局配置”“CLI Profiles”。Provider 模型能力继续使用内置目录；CLI Profiles 不恢复跨 Key 模型分组。每个 Profile 显示自身或继承的有效默认模型；用户可维护本机候选，并显式为已关联 Profile 获取模型列表。

登记与健康状态分离、缺失清理和明确重新关联的 DTO/事务契约见[连接引用核对与显式处理](connection-reference-consistency.md)。

## 2. 签名

普通 IPC 只接受稳定 ID、手选项和文件基线：

```text
list_connection_profiles() -> ConnectionList
create_connection_profile(input: CreateConnectionInput) -> ConnectionList
save_connection_base_urls(input: SaveConnectionUrlsInput) -> ConnectionList
save_connection_api_keys(input: SaveConnectionKeysInput) -> ConnectionList
get_connection_keys_for_management(connectionId) -> ProviderApiKeyManagementState
bind_global_connection(input: BindConnectionInput) -> ConnectionList
bind_cli_connection(input: BindConnectionInput) -> ConnectionList
create_cli_profiles(input: CreateCliProfilesInput) -> ConnectionList
delete_cli_profile(profileName, expectedFiles) -> ConnectionList
delete_connection_profile(connectionId, expectedFiles) -> ConnectionList
update_cli_profile_model_options(input: UpdateCliProfileModelOptionsInput) -> ConnectionList
fetch_cli_profile_models(input: FetchCliProfileModelsInput) -> ConnectionList
apply_cli_profile_model(input: ApplyCliProfileModelInput) -> ConnectionList
apply_cli_profile_reasoning_effort(input: ApplyCliProfileReasoningEffortInput) -> ConnectionList
open_cli_profile_file(profileName) -> ()
reorder_cli_profiles(input: ReorderCliProfilesInput) -> CliProfileList
```

`BindConnectionInput` 为 `{ target, connectionId, baseUrlId, apiKeyId, expectedFiles, authMode? }`；authMode 只用于 CLI，取 envKey/bearerToken。
`CreateCliProfilesInput` 为 `{ connectionId, baseUrlId, entries: { profileName, apiKeyId, authMode?, model?, overwriteExisting }[], expectedFiles }`；每条 entry 对应一个独立 `<name>.config.toml`，支持单次事务为同一连接档案的多把 Key 批量创建并行 Profile。`UpdateCliProfileModelOptionsInput` 为 `{ profileName, modelId, action: add|remove, expectedFiles }`；`FetchCliProfileModelsInput` 为 `{ profileName, useProxy, expectedFiles }`；`ApplyCliProfileModelInput` 为 `{ profileName, modelId, expectedFiles }`；`ApplyCliProfileReasoningEffortInput` 为 `{ profileName, reasoningEffort: string | null, expectedFiles }`；`ReorderCliProfilesInput` 为 `{ profileNames?, groupOrder?, expectedFiles }`。候选 owner 由后端当前绑定确定，前端不传 Key、Token、代理 URL 或绝对文件路径。
Rust 和 TypeScript 字段统一 camelCase，command 仅委托共享服务并在成功后发送安全刷新事件。

## 3. 请求、存储与环境契约

- `provider-preferences.json` v7 的 `connections` 保存档案名称/命名地址/版本、全局与 CLI 引用、CLI 候选模型和旧 `modelGroups` 快照。v1–v6 只读迁移，读取不写回，后续显式成功事务写出 v7。
  `providers.json` v3 的 `connectionKeys` 保存档案的命名 Key；已绑定 Provider 的条目只在内存投影，不另存 Key 或 URL 值副本。
- v1/v2 密钥与 v1—v5 偏好只读规范化（v5 CLI 绑定补 envKey）；旧 Provider 各自映射一个档案，不按相同值合并。
  首次显式保存才通过备份事务升级。v4 的 `gpt-6-astra/ultra` 精确兼容为 `max`，不可因 schema 升级漏掉。
- 同步范围由绑定与所选 URL/Key 的前后变化决定。未变化的全局/CLI 引用不核对或重写运行配置和
  用户变量；新建独立档案、改名称等操作不能被无关旧路由/文件/凭据漂移阻塞，也不能顺手修复、
  解除或接管旧引用。全局/CLI 显式关联即使绑定及解析值相同也核对目标；
  写后业务验证只覆盖本次真正写入的 CLI Profile。四文件指纹、动态备份及协调事务保护保持不变。
- 实际需要同步的全局绑定 TOML 路由属于可被外部修改的输入。核对旧引用时必须逐层使用
  `get` 检查 `model_providers`、Provider 和 `base_url`；路径缺失、Provider/地址类型不符或值漂移返回
  `EXTERNAL_MODIFICATION_CONFLICT`，不创建备份或覆盖外部内容。不得用链式索引触发 panic。
  刷新仅更新文件基线，不能修复旧引用漂移；无关新建可以继续，受影响的同步必须先处理实际冲突。
  TOML 无法解析或根 `model_providers` 非表时，继续保留既有配置解析错误。
- 新建档案的 Key 草稿只在当前遮挡表单中保留；提交开始、失败和刷新不清空，成功关闭、取消、收起
  或卸载时清空。busy 时禁止重复提交；保存事件的临时请求副本仍在结束后清理。后台刷新不得抹掉
  保存错误，用户手动刷新或重试才清除旧提示。普通 ConnectionList 不增加完整 Key。
- 创建、重命名、排序和选择保留现有 ID。绑定入口各自选择地址和 Key；保存共享实际值同步全部明确引用，其他入口不改选。
  被引用条目不能删除，有效档案至少一条地址和一把 Key。已有 Profile 只有显式关联或显式勾选确认覆盖（`create_cli_profiles` 的 `overwriteExisting: true`）才改写；改写前均纳入动态 `profiles.json` 备份并用 `toml_edit` 保留未知字段，且仅 ASCII 大小写不同的重名继续拒绝。
- `delete_cli_profile` 经 `TransactionService::execute_coordinated` 先将目标 `<name>.config.toml` 写入 `profiles.json` 备份，再原子删除目标文件并清理对应 `cli_bindings` / `model_groups` 引用；不自动删除连接档案 Key 或 Windows 用户环境变量，可通过备份恢复完整还原。
- `create_cli_profiles` 可在普通 Profile 创建表单中显式指定可选默认模型；不读取旧模型组快照推导默认值。模型 ID 仅允许安全 ASCII 字母数字和 `- _ . / :`，禁止前导 `-`，上限 240 字节；拒绝脱敏器识别出的敏感值。
- `CliProfile` 模型与推理等级投影独立于 Provider/认证解析：Profile 文件顶层 `model` / `model_reasoning_effort` 优先，其次全局 `config.toml` 同名顶层字段；来源均为 `profile` / `default` / `unset` / `unavailable`。TOML 可解析但缺少 Provider 时仍显示安全模型与等级；疑似敏感值或包含已知 Token/用户变量密钥时只显示不可用，不回传原文。`reasoningEffortOptions` 优先取当前有效模型在内置目录中的推理等级集合，未命中目录时提供受支持的通用 Codex 推理等级集合（`none / minimal / low / medium / high / xhigh / max / ultra`）。此投影不代表项目配置、CLI 参数或策略解析后的最终模型与等级。
- `ConnectionCatalog.modelOptions` 保存 `connectionKey(connectionId, baseUrlId, apiKeyId)` 或 `profile(profileName)` owner；同 tuple 入口共享 `manualModels` 与 `fetchedModels`。未关联 owner 不得包含自动获取结果。候选仅作提示，不证明实际可用。
- 候选事务从磁盘偏好读取基线，只合入 `modelOptions`。旧 Provider 的连接与 Key 在内存中成对补全；单独写回补全后的连接会使下次读取丢失 Key 投影。列表跳过已不存在的连接、地址或 Key 引用，保留文件原样。
- 模型对话框从当前绑定的已保存候选生成预览并复制同一条命令。仅在 `modelSource === 'profile'` 时过滤同 ID 候选并拒绝重复输入。手动候选仍按 ID 去重。继承的全局默认模型可以另存为手动候选或从已获取候选应用。其他 Profile 仍可看到共享候选，同 ID 来源合并为一个候选。已获取的候选可以同时保存为手动项，以便下次获取时保留。
- 只有用户点击获取时才发出 `GET <bound-base-url>/models`；后端校验 Profile 文件、binding 与当前 Token/用户变量。默认直连；代理仅使用已启用设置与本次显式选择。请求失败保留旧候选；成功空列表替换旧的 fetched 部分。Key/URL 真实值变化或删除时，同事务清理其 tuple；改名不清理。
- 普通列表只回传安全模型 ID、manual/fetched 来源与时间，不回传凭据、请求/响应正文、Header 或完整错误原文。复制其他模型只生成 `codex -p <name> -m <model>`（特殊 Profile 名遵循 `--profile=<name>`），不运行 CLI、不改写配置；应用到配置只设置当前 Profile 的顶层 `model`，推理等级的值与来源和其他 Profile 均不变。原启动命令继续不带 `-m`。即使模型 ID 未变，刷新时也要根据 `modelSource` 更新继承标记，清除已被过滤的选中项、预览和复制反馈。
- 模型对话框支持将任意候选模型通过 `apply_cli_profile_model` 一键应用为当前 Profile 的默认模型，同时 CLI Profile 卡片与模型对话框支持在当前模型后以括号展示当前推理等级并通过 `apply_cli_profile_reasoning_effort` 更改等级（或传入 `null` 移除独立 `model_reasoning_effort` 以恢复继承全局默认配置）：两者共用 `TransactionService::execute_coordinated_with_preflight` 事务路径，以 `toml_edit` 仅局部更新目标 `<name>.config.toml` 的对应顶层键（保留未知字段、注释与认证配置）、模型路径校验模型 ID 不含已知连接 Key 或文件内 Token、等级路径严格校验小写白名单、纳入动态 `profiles.json` 备份并在写后验证；若目标 Profile 已绑定且写入前 `profile_sha256` 与原文件精确匹配，则同事务从磁盘原始偏好同步更新 `cli_bindings[name].profile_sha256`（不落盘内存补全的旧 Provider 投影），若原本已外部漂移则保持原 `profile_sha256` 不变以免掩盖外部修改。
- CLI Profiles 卡片支持通过 `open_cli_profile_file` 使用 `notepad.exe` 打开指定 `<name>.config.toml` 进行人工编辑：前端仅传 `profileName`，后端经 `CliProfileService::resolve_profile_file` 校验 `valid_profile_name`、`codex_home` 及已存在祖先目录非符号链接/重解析点、目标为规范化目录内精确大小写匹配的普通文件，并仅将该规范化路径作为 `notepad.exe` 的单个参数；不向前端、日志或错误消息回显绝对路径或文件内容。
- CLI Profiles 支持分组顺序与组内 Profile 排序：顺序通过 `provider-preferences.json` v7 可选字段 `cliProfileOrder`（按有效 Profile 名）与 `cliProfileGroupOrder`（`connection:<id>` / `unavailable` / `unlinked`）持久化。`reorder_cli_profiles` 须从磁盘原始偏好读取基线（不落盘内存补全的旧 Provider 投影），经 `TransactionService::execute_coordinated_with_preflight`（`reorder_cli_profiles`）校对四文件指纹、持锁内复核当前可排序 Profile 或活动分组的精确排列并做写后验证。前端提供手柄拖拽与键盘 `↑/↓`，筛选、busy 或读取错误时禁用，失败自动回滚乐观顺序；删除 CLI Profile / 连接档案 / Provider 时清理对应排序残留。
- `provider-preferences.json` v7 中的 `connections.modelGroups` / `SavedModelGroup` 仅作为旧版数据保留：读取和普通写入保留已知字段，不执行启动清理或 schema 迁移；旧快照不展示、不枚举远程模型，也不驱动新 Profile 写入。显式删除关联 Profile、连接档案或 Provider 时，现有事务仍清理对应引用。
- 复制普通 Profile 的启动命令不执行 Codex。Profile 以 `-` 开头时使用 `--profile=<name>`。
- 所有创建、开发与验证使用 `AppPaths::for_test` 或成对 Relay 临时覆盖。Windows 原生验证仅使用随机隔离注册表子键。

### 动态备份与恢复

所有事务（包括普通 Provider 保存/切换）在存在 CLI 绑定时都备份其 Profile；当前操作的新目标另记录原先不存在状态。
禁止把目录中所有 `*.config.toml` 当成受管文件。`profiles.json` 是固定备份文件枚举，`metadata.json.profilesExisted` 记录是否必需；旧元数据缺字段默认为 false。
必要快照缺失必须在写入前拒绝；文件、环境恢复都通过同一协调器。首次关联前的恢复只在当前仍为 env 绑定且专用变量匹配受管 Key 时移除该变量；Token 绑定不接管遗留变量。
当前全局 TOML 损坏不阻止恢复有效快照；恢复仍要求必要的当前私有引用/Key 可验证，不猜测未知凭据。
环境旧值只在补偿所需内存中，不进入磁盘快照。解除、过期或卸载不自动清理用户 Profile、变量、Key 或备份。

## 4. 验证与错误矩阵

| 条件 | 必需结果 |
| --- | --- |
| 四文件指纹过期，或本次确实要同步的路由/环境漂移 | `EXTERNAL_MODIFICATION_CONFLICT` 或明确引用失效，不覆盖外部内容 |
| 仅无关旧引用漂移，新建独立档案或同步其它明确目标 | 成功；旧引用、运行配置、当前认证和用户变量保持原样 |
| 本次需同步的全局绑定仍存在，但 TOML 表缺失、Provider/地址字段缺失或类型不符 | `EXTERNAL_MODIFICATION_CONFLICT`，不 panic、不写入；前端结束 busy 并显示安全错误 |
| 档案/条目被引用 | `CONNECTION_ENTRY_IN_USE` |
| Profile 名称无效、重复或与未受管文件冲突 | `INVALID_CLI_PROFILE_NAME` / `CLI_PROFILE_NAME_CONFLICT`，不写入 |
| 显式默认模型 ID 不安全 | `INVALID_MODEL_ID`，不写入 |
| 手动模型 ID 不安全 | `INVALID_MODEL_ID`，不写入 |
| 手动候选排队期间目标 Profile 被替换或删除 | 写锁内复核 Profile 指纹，返回 `EXTERNAL_MODIFICATION_CONFLICT` 并保留原偏好 |
| 未关联 Profile 尝试自动获取 | `PROFILE_CONNECTION_REQUIRED`，不读取外部 Token/变量、不发请求 |
| Profile 文件、env 用户变量、绑定或文件指纹在获取期间变化 | `EXTERNAL_MODIFICATION_CONFLICT`，不保存响应结果 |
| 应用默认模型或推理等级时 Profile 不存在、TOML 损坏、路径不安全、模型含凭据或等级不在白名单 | 分别返回 `CLI_PROFILE_NOT_FOUND` / `INVALID_CONFIG_TOML` / `UNSAFE_PROFILE_PATH` / `INVALID_MODEL_ID` / `INVALID_MODEL_REASONING_EFFORT`，不写入、不建备份 |
| 打开 Profile 文件时名称非法、路径穿越、大小写不匹配、符号链接或缺失 | 分别返回 `INVALID_CLI_PROFILE_NAME` / `UNSAFE_PROFILE_PATH` / `CLI_PROFILE_NOT_FOUND` / `OPEN_CLI_PROFILE_FILE_FAILED`，不回显路径 |
| CLI Profiles 排序列表为空、缺项、重复、含未知分组或与磁盘漂移 | 返回 `INVALID_CLI_PROFILE_ORDER` 或 `EXTERNAL_MODIFICATION_CONFLICT`，不写入；前端回滚乐观顺序并提示安全错误 |
| Models 接口不支持、401/403、429、无效响应或超限 | 稳定安全错误；保留已保存候选，允许手动维护 |
| 全部触及资源恢复并验证 | `TRANSACTION_FAILED_ROLLED_BACK` |
| 恢复未知或 marker 清理失败 | `ROLLBACK_INCOMPLETE`，保留待核对状态 |
| 创建失败后刷新/重试 | 遮挡表单保留输入；成功或退出表单清空，不自动重放写操作 |
| 用户环境持久回读成功 | 只说明已保存，提示重开终端；不得说明已运行终端热更新 |

## 5. 良好、基线与错误用例

- 良好：用户从连接档案中为两把 Key 显式创建两个独立 Profile；指定默认模型的入口只使用表单值。
- 良好：旧档案绑定已漂移时仍能创建新档案，且旧配置精确保持；修改旧档案被引用的共享值仍拒绝。
- 基线：既有模型组快照经偏好读取和普通事务序列化后保留，不被应用到新 Profile；显式删除目标仍清理对应快照。
- 错误：只恢复私有 JSON 导致变量继续使用新 Key；普通 Provider 备份遗漏动态快照；恢复覆盖未关联用户文件。

## 6. 必需测试及断言点

- connection_workflow/connection_service_tests：旧格式读取不写、多个入口独立关联、共享同步、占用删除、未知 TOML 保留及备份精确恢复。
- 创建连接回归覆盖已迁移全局绑定的表删除、空表、Provider 删除/非表、地址缺失/非字符串/改值，
  以及 Token/env CLI 文件修改/缺失和用户变量漂移：无关创建成功、旧字节/绑定/变量保持；显式
  重存原全局关联仍校验目标，实际修改
  被引用值返回冲突、四文件指纹和备份数量不变。另一个新 CLI 目标可以独立绑定。
- 创建时旧四文件指纹仍拒绝且无写入，刷新基线后可成功。前端通过真实表单和 typed service mock
  验证失败→刷新→重试、后台/排队刷新保留错误、busy 防重及成功/取消/收起/卸载后清空输入。
- coordinated_tests/隔离 Windows 原生测试：第二文件失败、暂存/提交/回读/marker 失败，恢复全部字节、类型和存在状态；新增外部引用不能被覆盖。
- `connection_service_tests`：合法显式模型仍写入；非法模型 ID 返回 `INVALID_MODEL_ID` 且不写入；旧 `modelGroups` 快照往返保留且不再驱动新 Profile；删除 Profile/连接档案/Provider 时只清理关联目标的快照。
- `CliProfileCatalog`：Profile 自身模型、继承模型、未设置、无 Provider 与损坏配置投影。
- `provider-preferences`：v6→v7 只读迁移、旧 modelGroups 保留、tuple/profile owner 校验与候选 round-trip。
- `connection_service_tests`：tuple 共享、URL/Key 变更失效、Profile/连接删除清理、未关联手动候选、绑定复核、显式获取和失败保留。
- 旧版 Provider 仅保存候选后仍能列出原命名 Key；陈旧连接、地址、Key 候选不妨碍其他入口读取。全局 Provider 删除入口与连接删除入口同时覆盖候选清理。
- `CliProfileModelDialog.test.ts` / `CliProfilesView.test.ts`：模型与括号内当前等级来源显示、继承默认模型仍可添加或应用、Profile 独立模型重复拦截、共享候选来源合并和按 Profile 过滤、同模型 ID 写入后清理命令预览和复制反馈、应用失败重试、手动增删、带 `-m` 复制、一键应用模型到当前 Profile 配置并刷新默认模型、卡片与模型对话框更改推理等级及恢复继承默认、卡片记事本打开配置及错误提示、分组与组内 Profile 拖拽/键盘排序、筛选禁用与失败回滚、未关联不出现获取按钮、显式代理选择、获取失败保留列表、busy/关闭/晚响应。
- `cli_profile_service_tests` / `connection_service_tests` / `commands::tests`：`resolve_profile_file` 与 `open_cli_profile_file` 路径穿越/大小写/目录伪装/缺失拒绝；`CliProfileCatalog` / `CliProfileService` 推理等级分层投影、目录/通用选项与凭据隐藏；`apply_cli_profile_model` 与 `apply_cli_profile_reasoning_effort` 的 `toml_edit` 局部写入/清除、未漂移绑定 `profile_sha256` 同步、已漂移绑定不伪造匹配、旧 Provider 投影保留、动态备份恢复与凭据/非法等级/损坏 TOML 拒绝；`reorder_cli_profiles` 的 Profile/分组排序持久化、事务备份、精确排列与指纹冲突校验、外部新增平滑追加及删除残留清理。
- 路径安全和 Provider 工作流继续覆盖默认路径哨兵；实际 CLI 执行、人工安装、升级和 Authenticode 均需独立证据。

## 7. 错误与正确做法

错误：遍历全部 Profile 文件备份，或前端读取完整 Key 后拼接启动命令。

正确：只备份绑定与当前操作目标；Profile 创建只传 Key ID，由后端解析 Key；普通默认模型必须来自用户当前显式输入并通过后端安全校验。

错误：对旧绑定直接读取 `doc["model_providers"][provider]["base_url"]`；列表刷新后的新指纹只能证明
编辑基线一致，不能证明旧引用路径仍然存在。

正确：逐层 `get(...).and_then(...)`，将缺失和不匹配映射为冲突；保留用户外部修改并结束请求。

错误：创建无关档案也遍历并验证全部历史引用；刷新只能更新文件指纹，旧路由不匹配仍导致永久冲突。

正确：先比较绑定与解析值，跳过未变化的运行目标；只对真正触及的引用保留冲突检查与写后验证。

错误：在 `emit('create', input)` 前清空 Key，后端拒绝后只能要求用户重新输入。

正确：当前局部表单保留草稿，失败后允许手动重试，成功或退出时借助组件生命周期清理。
