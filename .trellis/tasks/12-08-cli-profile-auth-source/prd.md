# CLI Profiles 认证方式识别、编辑与切换

## 目标与用户价值

CLI Profiles 识别 `env_key` 与 `experimental_bearer_token`，按对应来源管理 Key，支持主动切换。直接 Token 模式的验收目标是在原终端重新启动 Codex 即可使用新值，减少环境变量更新对新终端的依赖。

## 用户已决定的范围

2026-12-08 头脑风暴已确认三项产品决定：

1. 包含识别、对应编辑和两种方式的手动切换；现有 Profile 不自动迁移。Relay 已生成并关联的 Profile 同样可切换。
2. 通过模型分组新建 Profile 时默认配置内 Token，保留环境变量选项；复用既有 Profile 不套用新建默认值。
3. Profile 卡片内改 Key 或切换只影响当前 Profile。继承的认证需要局部独立，不改共享默认来源。

2026-12-08 用户明确要求“开始实施”，批准按本方案开发。

## 开发前基线

- 当前解析器只接受 `env_key`，把直接 Token 列入不支持认证：`src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs:283`、`src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs:310`。
- 外部 Profile 的编辑基线和写入服务均绑定环境变量：`src-tauri/crates/codex-relay-core/src/services/cli_profile_service.rs:72`、`src-tauri/crates/codex-relay-core/src/services/cli_profile_service.rs:232`。
- 已关联 Profile 的独立改 Key 入口由后端拒绝，凭据归连接档案管理：`src-tauri/crates/codex-relay-core/src/services/cli_profile_service.rs:73`。
- 关联和模型组生成固定输出专用 `env_key`：`src-tauri/crates/codex-relay-core/src/services/connection_state.rs:118`、`src-tauri/crates/codex-relay-core/src/services/connection_state.rs:145`。命令完整性与恢复也依赖变量，需共同调整，见 `.trellis/spec/project/connection-model-groups.md`。
- 上游定义和认证代码已核对：Token 字段存直接 Bearer Token；双字段时先读取 `env_key`，环境变量缺失即返回错误，不回退 Token。研究固定到 `openai/codex@ba4acf380d867a9369b8f3131166e0b5af6b01dc`；链接与边界见 `research/findings.md`。

## 功能需求

| ID | 可观察行为 |
| --- | --- |
| R1 | 列表显示“Windows 用户环境变量”或“配置内 Token”、设置状态、可确认的命名 Key、继承与关联状态。直接 Token 不显示无关的用户变量/Relay 进程状态。 |
| R2 | 外部 Profile 的普通更换 Key 保留认证方式：独立环境变量写指定用户变量；独立 Token 写该 Profile 对应 Provider 字段。仅在共享/继承隔离必需时建立局部凭据目标。 |
| R3 | 用户显式选择认证方式并保存才切换。目标有效配置不能被另一认证字段或继承残留抢占；不以环境变量缺失为由静默改用 Token。 |
| R4 | 继承认证或共享环境变量时只为当前 Profile 建立独立认证，不修改全局配置、其他 Profile 或原共享变量。必须派生局部 Provider 时保留当前有效 Provider 选项，并说明该 Provider 形成局部配置快照。 |
| R5 | 新模型组 Profile 默认 Token，可选环境变量；既有配置刷新、重启、升级、组复用不会隐式转换认证方式。 |
| R6 | 已关联 Profile 在关联表单选择方式和 Key；档案仍是 Key 权威来源。修改共享 Key 值仍按现有契约同步全部明确引用，每个引用保留自己的认证方式；仅改当前关联选择不改其他入口。 |
| R7 | 外部 Profile 支持手输新 Key、使用已有的同供应商命名 Key。切换可沿用后端可确定的当前 Key；无法确定时要求输入或选择，不从其他终端或 `auth.json` 猜测。 |
| R8 | 直接 Token 保存提示重新启动 Codex；环境变量保存保留终端环境刷新提示。两者均不承诺已运行的 Codex 会话热更新。 |
| R9 | 两种模式都支持事务备份、冲突检测、失败回滚和显式恢复；混合模式连接同步、命令可复制状态和重启后的展示一致。 |

## 约束与兼容性

- 继续只承诺用户默认配置与独立 Profile 的静态叠加结果，不冒充项目配置、命令行参数或受管策略下的完整解析。
- 保留自定义 Responses Provider 的支持边界；其他主认证机制或无法确定的组合只读，给安全原因，不静默转换。
- 密钥原文仅在专用输入、后端必要处理、现有密钥文件、目标 Token 配置及其敏感事务快照中存在；不进入普通 DTO、普通前端状态、日志、通知、Git、任务材料或备份元数据。
- 新值继续满足非空、无首尾空白和控制字符、最多 4096 UTF-8 字节；表单提交、取消、切换和卸载清空草稿。
- 写入使用共享 `TransactionService`、配置/凭据基线、备份、同目录临时文件、解析、原子替换、写后验证和可验证回滚；TOML 保留未知内容。
- 改用 Token 不自动删除旧用户变量，也不再同步旧变量；切回环境变量重新做专用性、共享、系统同名、类型与冲突检查。
- 旧绑定保持环境变量语义；私有偏好只读迁移，成功用户事务才保存新格式。备份缺必要内容或恢复无法确认时拒绝覆盖。
- 开发及自动化测试只使用 `AppPaths::for_test` 或成对 Relay 临时路径覆盖；不读写真实用户 Codex/Relay 数据。fixture 只用 `test-key-*-not-real`。

## 验收标准

| ID | 场景与预期 | 对应需求 |
| --- | --- | --- |
| AC1 | 独立 env Profile 被正确标识；更换后只改指定用户变量，Token 字段和无关文件不变。 | R1、R2 |
| AC2 | 独立 Token Profile 可设置/更换和匹配 Key 名称；用户变量不参与读取、写入或 Windows 刷新通知。 | R1、R2、R7 |
| AC3 | 双字段按 env 优先展示，并提示 Token 被遮蔽；缺失变量不呈现 Token 已生效。字段类型错误不回退，空 Token 展示未设置且允许重新设置。 | R1、R3 |
| AC4 | 两向切换后由目标来源认证；默认层残留字段不能抢占，旧变量保留；无法取得当前 Key 时无部分写入并引导选择来源。 | R3、R7 |
| AC5 | 继承/共享场景编辑只改变当前 Profile 及其必要私有元数据/专用变量；全局与其他 Profile/原共享变量字节或值不变。 | R2、R4 |
| AC6 | 新建默认 Token、显式 env、旧组复用保留方式；取消预览与失效 plan 均不写文件或变量。 | R5 |
| AC7 | 同一连接档案关联两个不同认证模式的 Profile；改共享 Key 后分别更新 Token/变量，不改模式；独立 Key 保存仍不能绕过关联。 | R6 |
| AC8 | 旧偏好加载无写入；显式事务升级、重启、混合模式备份恢复和模型命令完整性均正确，未知认证模式安全拒绝。 | R5、R9 |
| AC9 | 写入、验证和恢复故障保留真实错误：验证恢复成功才报告已恢复，否则 `ROLLBACK_INCOMPLETE`；外部修改、过期/重复令牌不被覆盖。 | R9 |
| AC10 | 假 Key 不出现在普通 IPC、DOM 文本、错误、Debug、日志、元数据或命令行；安全临时路径隔离有效；两种模式的生效提示有区别。 | R1、R8、R9 |

## 范围外

- 已运行的 Codex 或其他终端热更新、进程内环境注入、自动重启 CLI。
- 修改全局 Provider 的既有 `auth.json` 认证架构，或增加 OAuth、命令认证、认证 Header、系统变量管理。
- 加密密钥库、自动清理旧变量/旧 Provider、发布安装包。

## 规划状态

三项范围决定及实施授权已记录；进入 `design.md` 与 `implement.md` 定义的行为切片，验证证据随实施追加。
