# 连接档案、模型分组与启动命令

## 目标与状态

将 Base URL 和 Key 抽为可复用连接档案，供全局配置与 CLI Profiles 手动关联；在 CLI Profiles 按实际返回的模型集合整理启动入口，减少重复配置和手工拼接命令。

状态：R1—R12 已按用户授权完成，功能集成验收和 v0.6.0 正式发布、在线核验均通过。功能证据见 [acceptance.md](acceptance.md)，发布证据见 [release-evidence.md](../12-08-connection-model-groups-release/release-evidence.md)；本轮收尾将归档相关父子任务并普通推送全部记录。

## 术语

用户要求替换“默认供应商”名称，并委托 AI 提出建议。整体方案采用以下建议文案：

| 展示名 | 含义 |
| --- | --- |
| 连接档案 | 一个具名集合，包含多个 Base URL 与多个 Key，可被多个入口关联 |
| 全局配置 | 原“默认供应商”页签，管理直接运行 Codex 时使用的连接与内置模型偏好 |
| CLI Profiles | Codex 命名启动配置，以及本轮新增的模型分组与命令复制入口 |

## 已确认事实

- 当前 URL 与 Key 已是两个独立列表，但归属各 Provider。证据：`src-tauri/crates/codex-relay-core/src/models/provider.rs:87`、`.trellis/spec/project/provider-multi-credentials.md:13`。
- CLI Profiles 目前只发现已有独立文件并生成启动命令，DTO 没有模型集合或共享引用。证据：`src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs:30`、`src-tauri/crates/codex-relay-core/src/models/cli_profile.rs:46`。
- 当前 Key 复用是写入同 Provider 的 Windows 用户变量，尚非持续共享关联。证据：`.trellis/spec/security/profile-environment-credentials.md:23`、`src-tauri/crates/codex-relay-core/src/services/cli_profile_service.rs:163`。
- 现有模型能力来自静态目录；网络基础设施执行 Responses 可用性探测。证据：`src-tauri/crates/codex-relay-core/src/services/provider_preference_service.rs:39`、`src-tauri/crates/codex-relay-core/src/infrastructure/provider_http.rs:66`。
- 已移除跨 Provider“仅应用连接”覆盖；新功能采用显式档案引用。证据：`.trellis/tasks/archive/2026-11/11-27-remove-provider-connection-override/prd.md:5`。

## 已确认需求

- **R1：共享档案。** 一个连接档案包含多条具名 Base URL 和多把具名 Key。全局配置和 CLI Profiles 可手动关联档案，两组条目分别管理。
- **R2：模型功能范围。** 首版远程模型获取与分组仅用于 CLI Profiles；全局配置继续使用现有内置模型目录及其推理强度/Fast 能力。
- **R3：单地址批量获取。** 手动选择档案中的一个 Base URL，再一键获取该档案所有 Key 的模型列表。结果归属实际请求的 URL 与 Key。
- **R4：按模型列表分组。** 模型列表相同的 Key 归为同一组。
- **R5：每组一个启动入口。** 每组对应一个 CLI Profile；用户从组内手动选一把 Key，并从该组模型列表选模型，复制一条 `codex -p xxx -m xxx` 命令。
- **R6：名称调整。** 原“默认供应商”入口改名；本方案建议“全局配置”，共享集合建议称“连接档案”。
- **R7：先预览再应用。** 获取和编辑分组草稿不改写启动配置。选好各组 Key、名称与初始模型后，点击“应用分组”统一生成或更新；复制自身不隐式保存草稿。
- **R8：共享值自动同步。** 保存档案某条 URL/Key 的新实际值时，同步所有明确引用该条目的全局配置与 CLI Profiles，同步不改各入口既有选择。值修改令相关模型结果过期，不自动发起网络请求或重建分组。

## 配套需求

- **R9：引用、删除与迁移。** 档案和条目使用稳定 ID，各入口独立保存所选档案及条目引用，不另建 Relay 密钥值副本。被引用的档案或条目须先解除/更换引用才能删除；每个有效档案至少保留一条地址和一把 Key。既有 Provider 各自映射为一个档案，保留名称、顺序、全部条目和当前选择；不按相同值自动合并不同来源。兼容读取不写盘，后续显式保存经备份事务落地。已有 CLI Profiles 保留，按需手动关联；同名未知文件不覆盖。
- **R10：模型获取和判等。** 首版支持 OpenAI 兼容 Models 接口与现有 Bearer Key。模型 ID 精确去重、排序后比较，大小写保留；在同一档案、所选地址范围内分组。成功空列表、失败、取消、过期和未获取均可区分，失败不作为空集合归组。提供进度、取消和失败重试；启动和普通刷新不隐式请求模型接口。
- **R11：保存结果与重新分组。** 保存已应用组的上次模型列表、获取时间和来源版本；重启可展示并明确标注历史结果。重新获取先生成预览；相同模型集合可沿用受管组身份，拆分/合并不按序号覆盖旧名称。旧启动文件保留，用户可明确选择更新受管入口；未使用的旧组不自动删除。修改实际请求目标后，旧列表不能作为新目标的有效结果。
- **R12：安全及可验证写入。** 普通状态、命令、日志、事件和错误不含 Key；专用 Key 管理器沿用短期明文与关闭清空规则。共享值同步和分组应用须预检全部目标，经共享事务协调、指纹、备份、局部修改、回读和可验证回滚；失败或恢复未知如实报告。保留用户未知 TOML、权限与工具配置。环境变量保存不代表已运行终端即时更新。开发与验证仅使用隔离路径和假 Key。

## 范围外

- 全局配置远程模型发现、自动轮询 Key、自动故障转移、负载均衡。
- 自动执行复制的命令、自动推理探测每个模型、由模型名称推断 Fast/推理强度。
- 首版通用接口适配器、自定义认证脚本和非 OpenAI 兼容枚举协议。
- 擅自改造全部外部 CLI Profiles、删除旧启动入口、改写现有 Codex 权限或沙箱策略。

## 验收标准

- [x] **AC1 / R1、R9：** 创建两条 URL、两把 Key 的档案后，全局配置和两个 CLI Profiles 可关联同一档案，并各自选择条目。
- [x] **AC2 / R6：** 导航、相关提示、README 和“关于”使用一致术语，明确区分档案与原生 CLI Profile。
- [x] **AC3 / R2：** 全局配置保留内置模型与能力判断，CLI 发现结果不改变其模型选项。
- [x] **AC4 / R3：** 选择 URL A 批量获取两把 Key 时仅产生 A 上的请求，URL B 无请求。
- [x] **AC5 / R4、R10：** 相同 ID 集合在顺序不同或存在重复 ID 时归一组；不同集合分开；失败项与成功空列表单独展示。
- [x] **AC6 / R5：** 同列表的两把 Key 形成一个组和一个 CLI Profile；所选 Key、Profile 路由及命令中的模型对应一致。
- [x] **AC7 / R7：** 获取、预览和草稿编辑期间启动文件、认证及用户变量不变；显式应用后才生成并验证配置，复制不隐式写入。
- [x] **AC8 / R8：** 保存一条被全局配置和两个 CLI Profiles 引用的 Key 新值时，三处受管引用均更新；其他条目选择不变；无隐式模型请求。
- [x] **AC9 / R9：** 重命名不改变身份；占用删除、同名未知文件和过期指纹拒绝写入；解除或改选引用后才允许合法删除。
- [x] **AC10 / R9：** 旧 Provider 数据只读展示且不丢失；首次显式迁移有备份；已有外部 CLI Profiles 内容保持原状直到手动关联。
- [x] **AC11 / R10、R11：** 取消、失败重试、来源修改及晚响应不会产生错误分组；保存结果可重启展示，来源过期明确标注且不能用于新目标。
- [x] **AC12 / R11：** 重新获取产生拆分/合并时先展示预览，旧文件不被隐式重命名、覆盖或删除。
- [x] **AC13 / R12：** 普通 DTO、输出和命令不含 Key；恶意/特殊模型 ID 不得生成额外可执行语句；测试仅访问隔离数据。
- [x] **AC14 / R12：** 共享值同步或组应用在冲突、文件/环境写入失败时验证所有已触及资源恢复；无法确认时明确失败和待处理状态，不报告部分成功为完整成功。

## 交付映射与审阅

| 子任务 | 负责范围 | 显式依赖 |
| --- | --- | --- |
| `../12-08-shared-connection-profiles/` | R1、R6、R8、R9 及共享事务边界 | 无 |
| `../12-08-cli-model-discovery/` | R2、R3、R4、R10 及发现结果契约 | 连接档案子任务 |
| `../12-08-cli-group-launch-profiles/` | R5、R7、R11 及原生 Profile 应用/复制 | 前两个子任务 |

R12 贯穿全部子任务；父任务负责完整需求映射与跨子任务集成审查。技术设计见 `design.md`，实施顺序、公开行为切片和验证计划见 `implement.md`；证据见 `research/findings.md`。三个功能子任务已通过集成检查，验收证据见 [acceptance.md](acceptance.md)；v0.6.0 的远端构建、独立验签、正式发布、Latest 和历史清理均已核验，见 [发布证据](../12-08-connection-model-groups-release/release-evidence.md)。
