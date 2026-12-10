# 连接档案与 CLI 模型分组契约

## 1. 范围与触发条件

修改共享地址/密钥、全局配置绑定、原生 CLI Profile、Models 枚举、分组应用、历史快照或动态备份时适用。
界面区分“连接档案”“全局配置”“CLI Profiles”。全局配置继续使用内置模型能力目录；远程模型仅用于 CLI Profiles。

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
start_cli_model_discovery(input: { connectionId, baseUrlId, useProxy, retryBatchId? }) -> ModelDiscoveryBatch
get_cli_model_discovery(batchId) -> ModelDiscoveryBatch
cancel_cli_model_discovery(batchId) -> ()
list_cli_model_groups() -> SavedModelGroupState[]
prepare_cli_model_groups(input: { batchId, choices: ModelGroupChoice[] }) -> { id, profileNames }
apply_cli_model_groups(planId) -> SavedModelGroupState[]
get_cli_model_group_command(profileName, model) -> string
```

`BindConnectionInput` 为 `{ target, connectionId, baseUrlId, apiKeyId, expectedFiles, authMode? }`；authMode 只用于 CLI，取 envKey/bearerToken。
`CreateCliProfilesInput` 为 `{ connectionId, baseUrlId, entries: { profileName, apiKeyId, authMode?, model?, overwriteExisting }[], expectedFiles }`；每条 entry 对应一个独立 `<name>.config.toml`，支持单次事务为同一连接档案的多把 Key 批量创建并行 Profile。
`ModelGroupChoice` 为 `{ groupId, profileName, keyId, model, reuseExisting, authMode? }`；新组默认 Token，复用既有组保留方式；同一 `groupId` 允许按不同 `keyId` 展开为多条选择（禁止同批次 `(groupId, keyId)` 重复及 `profileName` 忽略大小写重名）。
Rust 和 TypeScript 字段统一 camelCase，command 仅委托共享服务并在成功后发送安全刷新事件。

## 3. 请求、存储与环境契约

- `provider-preferences.json` v6 的 `connections` 保存档案名称/命名地址/版本、全局与 CLI 引用、已应用模型快照。
  `providers.json` v3 的 `connectionKeys` 保存档案的命名 Key；已绑定 Provider 的条目只在内存投影，不另存 Key 或 URL 值副本。
- v1/v2 密钥与 v1—v5 偏好只读规范化（v5 CLI 绑定补 envKey）；旧 Provider 各自映射一个档案，不按相同值合并。
  首次显式保存才通过备份事务升级。v4 的 `gpt-6-astra/ultra` 精确兼容为 `max`，不可因 schema 升级漏掉。
- 同步范围由绑定与所选 URL/Key 的前后变化决定。未变化的全局/CLI 引用不核对或重写运行配置和
  用户变量；新建独立档案、改名称等操作不能被无关旧路由/文件/凭据漂移阻塞，也不能顺手修复、
  解除或接管旧引用。全局/CLI 显式关联与模型组应用仍包含明确目标，即使绑定及解析值相同也核对目标；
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
- 模型获取由用户显式触发，只访问所选 URL 的 `/models`；保留服务路径前缀，不猜测 `/v1`。
  当前使用串行有界请求、5 秒连接/30 秒总超时、2 MiB 响应与 10000 项结构上限，禁止跟随重定向。
  只在 Rust 网络边界短期解析 Bearer Key；ID 不得包含本批次任一 Key 或可执行字符。
- 每 Key 状态区分 pending/running/success/failed/cancelled；成功空列表保留且不生成启动组，失败不并入空组。
  模型 ID 精确去重并排序，大小写保留；重试复用同来源成功项，只请求失败或取消项。
- 批次最多保留 8 份且同时只运行一份。取消已完成批次幂等成功。来源指纹变化清除有效分组并取消请求；晚响应不恢复旧结果。
- 获取和草稿编辑只产生预览；5 分钟有效、单次消费的 plan 绑定受管文件基线。
  名称唯一、组内 Key、组内模型、来源版本和现有文件所有权须在写入前核对；同名外部文件不覆盖。
- 每组一个 `<name>.config.toml`，用 `toml_edit` 局部固定 Provider 路由、地址、所选认证和初始模型，保留未知配置与继承语义。
  env 专用变量优先 `RELAY_PROFILE_<名称 SHA-256 前 20 位大写>_API_KEY`，被占用时可加八位大写十六进制后缀；Token 写 Profile 字段，不启动环境事务。不接受前端提供任意注册表路径或变量名。
- 应用由 TransactionService 共享锁协调四文件、所有目标 Profile 与 KTM 用户变量事务：全量预检、备份、暂存、解析、原子替换、回读与可验证补偿。
  提交前和回读时再次检查系统同名变量及外部共享引用。恢复失败保留非秘密 marker，禁止后续静默覆盖。
- 已应用组保存模型列表、Key ID 成员、来源版本、获取时间、初始模型和名称。重启展示“上次获取”；来源/路由/当前认证目标漂移时禁用命令。
  相同集合可显式复用受管入口，拆分合并保留旧文件，不按序号覆盖或删除。
- 复制仅生成并复制 `codex -p <name> -m <model>`，不写配置或执行。Profile 以 `-` 开头时使用 `--profile=<name>`。
  ID 只允许安全 ASCII 字母数字和 `- _ . / :`，禁止前导 `-`，上限 240 字节；不能拼接未经验证的外部模型 ID。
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
| 同名未知 Profile | `MODEL_PROFILE_NAME_CONFLICT` |
| plan 过期、重复消费、非法模型或成员 | `INVALID_CONNECTION_REFERENCE`，不写入 |
| 已有发现任务 | `MODEL_DISCOVERY_BUSY` |
| 请求代理但未启用 | `MODEL_PROXY_DISABLED` |
| URL、HTTP 状态、响应结构、大小或 ID 不合约 | 逐 Key 安全失败，不回显正文或 Header |
| 全部触及资源恢复并验证 | `TRANSACTION_FAILED_ROLLED_BACK` |
| 恢复未知或 marker 清理失败 | `ROLLBACK_INCOMPLETE`，保留待核对状态 |
| 创建失败后刷新/重试 | 遮挡表单保留输入；成功或退出表单清空，不自动重放写操作 |
| 用户环境持久回读成功 | 只说明已保存，提示重开终端；不得说明已运行终端热更新 |

## 5. 良好、基线与错误用例

- 良好：两把 Key 返回反序/重复的相同模型，整理为一组；用户选第二把 Key 后生成一个入口及对应模型命令。
- 良好：旧档案绑定已漂移时仍能创建新档案，且旧配置精确保持；修改旧档案被引用的共享值仍拒绝。
- 基线：未获取、失败和成功空列表均可展示，不隐式启动请求或创建 Profile。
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
- model_discovery/model_http：仅所选地址、两 Key 分组、失败重试、取消、晚响应、来源过期、重定向/大小/结构/敏感 ID 拒绝。
- group_launch_tests：预览不写、手选成员、同名冲突、两组部分失败恢复、单次 plan、历史回读及过期禁用复制。
- useModelGroups/ModelDiscoveryPanel：prepare 返回前 clear 使旧请求作废，不能继续 apply 或清除新批次；显式获取→手选→应用→复制链路不泄密。
- 路径安全和 Provider 工作流继续覆盖默认路径哨兵；实际 CLI 执行、人工安装、升级和 Authenticode 均需独立证据。

## 7. 错误与正确做法

错误：遍历全部 Profile 文件备份、前端读取完整 Key 后拼命令，或 prepare 返回后只检查组件是否仍挂载。

正确：只备份绑定与当前操作目标；发现/应用只传 ID，由后端解析 Key；异步返回同时核对操作序列和批次，草稿失效后禁止发出写操作。

错误：对旧绑定直接读取 `doc["model_providers"][provider]["base_url"]`；列表刷新后的新指纹只能证明
编辑基线一致，不能证明旧引用路径仍然存在。

正确：逐层 `get(...).and_then(...)`，将缺失和不匹配映射为冲突；保留用户外部修改并结束请求。

错误：创建无关档案也遍历并验证全部历史引用；刷新只能更新文件指纹，旧路由不匹配仍导致永久冲突。

正确：先比较绑定与解析值，跳过未变化的运行目标；只对真正触及的引用保留冲突检查与写后验证。

错误：在 `emit('create', input)` 前清空 Key，后端拒绝后只能要求用户重新输入。

正确：当前局部表单保留草稿，失败后允许手动重试，成功或退出时借助组件生命周期清理。
