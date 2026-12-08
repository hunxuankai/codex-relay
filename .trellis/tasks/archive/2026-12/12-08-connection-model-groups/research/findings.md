# 研究记录：共享配置、模型获取与 CLI 分组

日期：2026-12-08。阶段：规划；用户已确认每个共享档案包含多个 URL 与多个 Key，其余推荐按文中状态区分。

## 当前实现证据

| 主题 | 事实 | 证据 |
| --- | --- | --- |
| 工作区 | 供应商工作区已有默认供应商与 CLI Profiles 页签 | `src/App.vue:304` |
| Provider 资源 | 每个 Provider 各自保存命名 URL、命名 Key 与独立选择 | `src/types/provider.ts:31`、`src-tauri/crates/codex-relay-core/src/models/provider.rs:87` |
| CLI 发现 | 只读发现根目录独立 Profile 配置并与默认配置叠加 | `src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs:30` |
| CLI 命令 | 命令由后端基于合法 Profile 名生成，前端只复制 | `src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs:55`、`src/composables/useCliProfiles.ts:105` |
| CLI 状态 | DTO 没有模型字段或共享 URL/Key 引用 | `src/types/cliProfile.ts:26` |
| 复用 Key | 只提供同 Provider ID 的 Key 摘要，后端按所选 ID 解析真实值，再写 Windows 用户变量 | `src-tauri/crates/codex-relay-core/src/services/cli_profile_service.rs:92`、`src-tauri/crates/codex-relay-core/src/services/cli_profile_service.rs:163` |
| 模型来源 | Provider 模型能力来自静态目录，当前网络边界执行 Responses 可用性测试 | `src-tauri/crates/codex-relay-core/src/services/provider_preference_service.rs:39`、`src-tauri/crates/codex-relay-core/src/infrastructure/provider_http.rs:66` |
| 既往决定 | 已移除“仅应用连接”跨 Provider 覆盖，本次应定义显式资源关联 | `.trellis/tasks/archive/2026-11/11-27-remove-provider-connection-override/prd.md:5` |

主会话已抽查 CLI DTO、命令生成、剪贴板调用、来源约束与 Key 写入路径；辅助只读研究补充了 UI 入口和组件证据。

## 官方文档核验

本轮通过 Context7 查询 `/websites/developers_openai_api_reference` 和 `/openai/codex`，并通过 OpenAI Developer Docs 获取 Profile 文档及 Models OpenAPI 端点说明；没有访问真实供应商或本机用户配置。

- [Models List](https://developers.openai.com/api/reference/resources/models/methods/list)：官方接口为 `GET /v1/models`，Bearer 认证；列表从 `data[].id` 获取模型标识。基础元数据不提供 Relay 当前静态目录中的逐模型推理强度和 Fast 能力。
- [Models OpenAPI](https://api.openai.com/v1/models)：本轮读取的是文档工具提供的 OpenAPI 描述，没有向该 API 发起带凭据请求。契约包含无模型枚举权限的 403 情形；枚举失败不能据此认定推理调用必然失败。
- [Codex Profiles](https://learn.chatgpt.com/docs/config-file/config-advanced#profiles)：当前 Profile 为 `<name>.config.toml`，叠加默认用户配置；旧式 `[profiles.<name>]` 不属于新格式。
- [Codex CLI 共享参数](https://github.com/openai/codex/blob/main/codex-rs/utils/cli/src/shared_options.rs)：`-p` 选择 Profile，`-m` 指定模型；命令本身没有选择 Key 的参数。

OpenAI 官方文档不能替第三方接口保证相同路径和响应。整体方案将首版限定为 OpenAI 兼容 Models 接口；供应商特殊路径、认证脚本及其他枚举协议不在首版范围。

## 方案记录与整体审阅默认值

1. **共享配置的组织方式（已确认）**：用户明确一个 profiles 对应多个 Base URL 与多个 Key，全局配置入口及 CLI Profiles 手动关联它。建议该集合展示为“连接档案”，原“默认供应商”页签展示为“全局配置”。这两个名称是 AI 建议；数据关系是用户已确认要求。各使用入口独立保存 URL/Key 选中项作为整体设计默认值，不把它伪称为额外一次用户选项答复。
2. **模型发现目标（取址规则已确认）**：用户选择方案 A，手动选择关联档案的一个 Base URL，再获取该档案所有 Key 的模型列表，不自动遍历所有地址。实际结果归属所选 URL 与 Key；同一 Key 在不同 URL 的结果不可无依据复用。
3. **分组判等（整体审阅默认值）**：模型 ID 去重、按确定顺序排序后进行精确集合比较；保留大小写，不按条数、别名或交集归组。元数据不参与集合相等比较。
4. **批次状态和历史（整体审阅默认值）**：未获取、获取中、成功、成功空列表、失败、取消、旧结果明确区分。失败不伪装为空集合，旧结果不伪装成本轮成功。已应用组保存上次模型列表、时间和来源版本，未应用批次留在会话内；重启不隐式请求网络，来源值变更后必须重新获取该目标。
5. **组内命令及写入时机（已确认）**：每个模型组对应一个 CLI Profile；组内手动选用一把 Key，再从获取的模型列表选择模型，复制一条该组命令。用户进一步选择先预览并选好 Key/名称，再点击“应用分组”统一生成或更新配置；获取及草稿选择不直接写入启动配置。整体方案默认相同模型集合沿用受管身份，拆分/合并先预览，旧文件保留，用户明确选择更新已有受管入口，未知同名文件不覆盖。
6. **模型选择范围（已确认）**：用户选择方案 B，首版远程模型获取与分组仅用于 CLI Profiles；全局配置继续使用内置模型目录及其能力元数据。远程结果不进入全局模型选项，也不替换已有 Fast/推理强度判断。技术设计只固定 CLI 连接层，不新增能力目录或改变现有配置继承，不承诺任意枚举模型均可推理。
7. **复制安全**：外部返回的模型 ID 必须经参数生成边界处理，不能直接拼接可能被终端解释的内容。命令不含 Key，只复制，不自动执行。
8. **编辑传播（已确认）与迁移**：用户选择方案 B，保存档案某条 URL/Key 的新实际值时，自动同步所有明确引用该条目的全局配置与 CLI Profiles。与重新分组先预览再应用的规则分开：实际值更新不触发模型网络或分组结构重建。真正的共享关联新增受管 Profile TOML 与环境变量的协调职责；现有文件事务和 KTM 注册表事务不能未经验证地视为跨资源原子事务。需覆盖全部引用、外部修改、失败恢复和未知状态。

## 进一步核验及实施门禁

- 再次读取官方 Profiles 文档，确认 Profile 是覆盖默认用户配置的层，而不是所有其他选项的隔离环境；设计不承诺连接路由之外的完全隔离。
- Context7 返回上游 `codex-rs/models-manager/src/model_info.rs` 的未知模型 fallback 实现；它属于上游当前源码，不是本机特定版本已执行证据。普通 Models ID 列表仍不足以构造可信模型能力。
- 本仓库 `src-tauri/crates/codex-relay-core/src/infrastructure/codex_runner.rs:566` 的目录生成器包含测试说明、禁用工具和探测专用指令，属于兼容性探测，不复用于生产分组 Profile。
- 自动同步及批量组应用必须在实施中验证跨文件与原生用户变量协调。当前没有这些新行为的运行、失败恢复或原生验证证据；规划材料仅规定门禁，不将其写成已通过。
- 已建立三个 planning 子任务并保持父任务活动：共享连接档案 → CLI 模型发现 → 分组启动配置；任务依赖和验收映射已写入各自材料。

## 研究边界

- 规划检查使用临时执行的只读断言与 Git 差异检查，未向产品增加测试。编排首次因模板转义未执行；后续辅助检查曾把 Git 换行转换提示及禁用转换后的 CRLF 误判为空白失败。核对仓库 autocrlf=true 和文件实际换行后，使用原有转换规则区分普通提示与真实空白错误，17 个规划文件通过。未修改 Git 配置或为了检查重写全仓换行。
- 未执行应用、模型请求、Codex 推理或用户环境变量写入。
- 未读取、修改或删除真实用户 Codex 配置及 Relay 应用数据。
- 只写入本任务的规划资料，不修改当前产品规范；只有用户确认后才将新行为写入正式设计及后续规范更新范围。
