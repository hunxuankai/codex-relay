# 按模型来源处理同名候选

## 数据和写入边界

基线为 `6e308d0`。以下行号均以此版本为准。

- `src-tauri/crates/codex-relay-core/src/services/cli_profile_catalog.rs:322` 和第 342 行分别解析模型与等级。`src/types/cliProfile.ts:40` 提供 `modelSource`，等级有独立来源。界面不能用 `inheritsDefault`、等级来源或是否绑定来猜测模型来源。
- `src/views/CliProfilesView.vue:303` 保存候选到私有偏好，第 341 行才提交应用请求并刷新。沿用两次独立操作，应用时使用候选保存后的最新文件指纹。
- `src-tauri/crates/codex-relay-core/src/services/connection_service.rs:635` 处理候选，第 949 行的模型应用已支持写入与全局值相同的模型，第 984 行只设置顶层 `model`。复用现有事务与 IPC，不改变存储格式或备份流程，无需迁移。为验证继承模型固定且推理等级仍继承，增加隔离 Rust 事务回归测试。

## 界面调整

| 位置 | 拟调整的行为 |
| --- | --- |
| `src/views/CliProfilesView.vue:202` 和第 216 行 | 保留按当前绑定取候选、合并两种来源并排序的逻辑。只有 `modelSource === 'profile'` 且模型 ID 非空时，才从当前视图的临时集合排除该 ID。共享列表保持原样。 |
| `src/components/connections/CliProfileModelDialog.vue:57` 至第 64 行 | 从已传入的来源和当前值推导该 Profile 单独指定的模型。仅对它触发当前模型重复提示。保留格式检查、手动项去重及仅获取项可另存的规则。 |
| `src/components/connections/CliProfileModelDialog.vue:136` | 监听单独指定的模型值。即使 ID 相同，来源从 `default` 变为 `profile` 时也能清除刚失效的选中项及复制反馈。保留其他仍可用的选择。 |

`unset` 和 `unavailable` 继续保留原显示和校验规则。顶部当前模型仍展示实际生效值。保持现有按钮与两步交互，无需常驻新增一个全局候选。

## 兼容与回退

应用失败时沿用现有错误处理，刷新前不提前修改来源或删除候选。回退前端筛选及校验逻辑即可恢复原交互，已由用户明确保存的候选和模型继续保留。实现时同步修订 `.trellis/spec/project/connection-cli-profiles.md:62` 的过滤规则与第 125 行的测试要求，校正 `.trellis/spec/project/product-contract.md:24` 中“默认模型只能在创建时显式指定”的过时描述。
