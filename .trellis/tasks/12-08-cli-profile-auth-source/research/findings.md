# 认证来源研究记录

核对日期：2026-12-08。只读取仓库源码、规范、归档材料与公开上游源码；未读取真实用户 Codex/Relay 配置，未运行实际 CLI 或功能测试。

## 仓库证据

| 位置 | 观察 | 影响 |
| --- | --- | --- |
| `services/cli_profile_catalog.rs` | `Layers` 在 Provider 字段级合并默认配置与 Profile；直接 Token 被 `has_alternative_auth` 排除 | 不能只增加字段展示，必须调整实际分类和继承来源 |
| `services/cli_profile_service.rs` | 编辑基线强制变量名，列表和命名 Key 匹配只读用户变量，已绑定入口拒绝独立编辑 | 模式化 DTO/基线和编辑适配；绑定仍走连接引用 |
| `services/connection_state.rs` | `render_profile` 固定生成 `env_key`，`persist` 的无变化检查和写入都核对环境 | 同步与新建必须理解认证方式，Token 模式不能依赖遗留变量 |
| `services/group_launch_service.rs` | `binding_intact` 需要生成变量名及用户变量精确等于 Key | 不调整会把合法 Token 组错误标为失效，禁用命令 |
| `services/transaction_service/coordinated.rs` | 已有额外 Profile 快照/写入/验证；环境变更为空时不启动环境事务 | 可以复用协调器，不需要另建文件写入机制 |
| `services/connection_restore.rs` | 遍历当前与快照绑定，对每个入口均按固定变量恢复 | 需按快照与当前模式处理资源，含两向转换及遗留变量 |
| `services/provider_preference_service.rs` | 当前 v5，旧格式只读加载，未知版本拒绝 | v6 显式模式可避免旧程序无视新字段后重新写 env |

以上 Core 相对路径均位于 `src-tauri/crates/codex-relay-core/src/`。

## 上游固定版本证据

固定提交：`ba4acf380d867a9369b8f3131166e0b5af6b01dc`，通过公开 GitHub refs 和同提交 raw source 核对。Context7 与 OpenAI 官方文档用于定位，最终关键优先级核对实际源码。

- [字段定义](https://github.com/openai/codex/blob/ba4acf380d867a9369b8f3131166e0b5af6b01dc/codex-rs/model-provider-info/src/lib.rs#L174)：`env_key` 为环境变量名；`experimental_bearer_token` 为直接 Bearer Token。上游注释倾向环境变量，Relay 的本地明文配置/敏感备份按既有安全契约处理。
- [认证选择](https://github.com/openai/codex/blob/ba4acf380d867a9369b8f3131166e0b5af6b01dc/codex-rs/model-provider/src/auth.rs#L448)：先 `provider.api_key()?`，有值直接返回，再读 `experimental_bearer_token`。
- [环境变量读取](https://github.com/openai/codex/blob/ba4acf380d867a9369b8f3131166e0b5af6b01dc/codex-rs/model-provider-info/src/lib.rs#L541)：显式配置的变量缺失或 trim 后为空会返回错误；无 env_key 才返回无值。因此双字段缺失环境值不回退 Token。
- [认证组合校验](https://github.com/openai/codex/blob/ba4acf380d867a9369b8f3131166e0b5af6b01dc/codex-rs/model-provider-info/src/lib.rs#L431)：没有 command-backed auth 则该分支返回成功；有时拒绝与 env/token/requires_openai_auth 混用。这里只说明所核对分支，不宣称穷尽所有运行时策略。
- [配置层级](https://github.com/openai/codex/blob/ba4acf380d867a9369b8f3131166e0b5af6b01dc/codex-rs/config/src/loader/README.md#L24)：用户 Profile 高于用户默认配置；项目、CLI 和受管层仍可能覆盖它。
- [官方高级配置](https://learn.chatgpt.com/docs/config-file/config-advanced#custom-model-providers)：自定义 Provider 及 command-backed auth 的组合限制。

## 证据限制

- 上游 main 的静态事实不自动证明本机所有 CLI 版本相同。实施需要支持版本的隔离契约验证，不能仅靠版本字符串宣称兼容。
- 用户观察为直接 Token 改动后无需开新终端；尚未在本任务实际重放。计划只验证相同环境下重新启动 CLI 的行为，不声称运行中会话热更新。
- 任何 CLI 实验必须清空继承环境，设置临时 Home、工作目录和必要应用覆盖，只请求本地 Mock。无法隔离则不执行。

## 实施后 CLI 证据

2026-12-08 已显式运行隔离契约：Codex CLI 0.174.0，在完全相同环境下先后启动两次，仅更新临时 Profile 的假 Token，Mock 验证两个不同 Bearer；临时根删除后不存在断言通过。首次实验因临时 Provider 缺 name 失败，补齐实验字段后通过，未修改 CLI 或放宽门禁。
