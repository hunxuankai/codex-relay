# 连接引用核对与显式处理

## 1. 范围与触发条件

连接档案、全局/CLI 关联摘要、引用诊断、缺失登记清理和重新关联适用。基础共享、存储迁移和动态备份沿用[连接档案与 CLI Profiles](connection-cli-profiles.md)，不改变 Provider 与同 ID 档案的删除生命周期。

## 2. 签名

```text
list_connection_profiles() -> ConnectionList
prepare_connection_reference_repair(input: {
  scope: global|cli, target: string, observation: string, expectedFiles: FileSetFingerprint
}) -> { repairToken, reference, canClear, canRebind }
clear_missing_connection_reference(repairToken: string) -> ConnectionList
rebind_connection_reference(input: {
  repairToken, connectionId, baseUrlId, apiKeyId, authMode: envKey|bearerToken|null
}) -> ConnectionList
```

`ConnectionList.referenceStates` 为派生数组，每条含 `scope, target, connectionId, targetName, status, reasons, actualAuthMode, observation`。状态为 `matched | missingTarget | modified | unavailable`。修复输入拒绝未知字段；前端只传条目 ID 和方式，不提交旧秘密或目标文件正文。

## 3. 契约

- `globalBindings/cliBindings` 表达登记所有权，`referenceStates` 表达本次观察的健康状态。删除保护始终检查全部登记，不能按健康状态过滤。卡片显示登记数和需处理数；正常引用保留 ID，可定位具体全局详情/CLI 卡片。
- 定位等待目标载入，每次定位请求只执行一次；之后的列表/扫描刷新保留用户手动选择和焦点，不能重新选中或滚动旧定位目标。目标请求改变后才允许再次定位。
- 读取不创建文件、备份或迁移。沿用四文件的一致读取与最终指纹复核；CLI catalog 每次诊断只读一次，解析结果的来源指纹必须与独立目标观察匹配，目标再次变化时返回 `unavailable`，不能混用两个观察的认证方式与文件指纹。
- 全局核对 URL、受支持的 Responses 配置和当前活动入口的 `auth.json`。配置中存在 env、Token、其他认证表、认证 Header 或禁用主认证时，不允许通过只修改地址和 `auth.json` 处理这些不受支持的组合。
- CLI 按 catalog 的字段继承、认证优先级、严格文件指纹、URL、凭据和专用变量所有权核对。无法读取变量或目标不是普通安全文件时显示“暂无法核验”，不当作目标缺失。目录配置/偏好/密钥存储的整体读取失败继续报错，前端撤下旧目录结果并禁用旧基线写入。
- 新增安全名称字段必须经过通用脱敏；若名称包含后端已知档案 Key，隐藏名称，不能让普通列表或准备 DTO 回显凭据。原因只使用固定代码，实际 Key/变量值/Token 不进 DTO、日志、事件或修复会话。
- 会话由 `ProviderService` 的共享实例持有，命令临时取得的 `ConnectionService` 克隆共用同一集合。300 秒有效、最多 16 条、单次消费；同一目标重新准备使旧会话失效。消费身份保留至淘汰，锁内预检仍能识别排队期间的新会话；不能在调用入口删除身份后让排队请求失去撤销检查。
- 清理只允许已确认缺失的目标；从原磁盘偏好移除一条登记及该 CLI 的旧 `modelGroups` 快照。档案、命名地址/Key、实际配置、用户变量和其他入口保留。不把 hydrate 后的兼容投影单独写回，否则会丢失旧格式的 Key 成对补全。
- 清理和重新关联都经过完整 `execute_coordinated_with_preflight`：共享锁内重新核对会话、四文件、原 binding、目标观察、目录及必要环境基线；写前再核对，写后验证目标业务状态；失败按原字节和存在状态回滚。
- 清理虽不替换 Profile，仍须写后确认目标缺失。目标在准备/排队期间重现、登记改选、路径变为不可读或非普通文件，均拒绝执行。
- 重新关联只接管当前目标，其他绑定不改选、不同步。全局活动入口的 auth 同事务同步；CLI 继承路由需本地隔离，保留未知字段、默认配置和其他入口。env 选择安全专用变量，不能覆盖不匹配/共享/系统变量；切换方式保留旧变量。
- 目标受管内容已匹配、仅严格文件指纹变化时，显式确认只更新必要登记/指纹；Profile 仍纳入备份和前后核对，原字节不重写。已匹配的全局 auth 也不做无意义重写。
- KTM 用户变量在提交前仍是外部旧值。业务 validator 核对文件/认证路由与指纹；环境暂存值、提交及回读由协调器校验。不能在提交前用只读取已提交变量的 `binding_intact` 验证即将写入的新变量值。
- 普通保存/同步继续使用原有冲突保护；不能把漂移文件的新 hash 偷写回旧 binding 后调用普通保存。目标仍存在时不提供“直接忘记全局绑定”的新生命周期。
- 处理对话框只在明确确认后写入，取消保留异常。冲突/过期后丢弃 token，用户重新核对后才能重试；保留合法草稿，不自动重放。关闭/卸载使晚响应失效。默认焦点为“保留现状”；成功移除触发按钮后，关闭过渡结束时焦点回到所属摘要/卡片。
- 900×620 和窄于 620px 均需实际预览：至少六张卡片、长引用、单列窄窗口表单、正文可滚动且确认按钮可达。只使用开发态虚构数据，不启动访问真实配置的应用。

## 4. 验证与错误矩阵

| 条件 | 必需行为 |
| --- | --- |
| 已成功观察目标不存在 | `missingTarget`；保留登记并提供清理确认 |
| 目标存在且必要字段/严格指纹变化 | `modified`；普通同步仍冲突，提供显式处理 |
| 认证组合不支持、读取不完整或扫描不稳定 | `unavailable`；只刷新/查看原因，不提供强制覆盖 |
| 登记存在但前端缺少核对结果 | 暂无法核验，不冒充正常关联，不解除删除保护 |
| 准备基线/目标/环境/登记改变 | `EXTERNAL_MODIFICATION_CONFLICT`；保持外部内容 |
| token 过期、重复消费、同目标新会话替换 | `CONNECTION_REPAIR_EXPIRED`；锁内仍拒绝排队旧请求 |
| 无效条目或对不可处理状态请求修复 | `INVALID_CONNECTION_REFERENCE` 或对应安全错误 |
| 写入失败且全部原态验证恢复 | `TRANSACTION_FAILED_ROLLED_BACK` |
| 无法确认补偿/marker 清理 | `ROLLBACK_INCOMPLETE`，保留备份与待核对状态 |

## 5. 良好、基线与错误用例

- 良好：全局目标消失、CLI 认证方式改变、另一个 CLI 文件缺失同时可见；刷新不写入。
- 良好：清理旧 CLI 记录保留档案/Key/旧变量，备份恢复后旧记录再次按实际状态核对。
- 基线：旧 v5 env 绑定和未持久化的旧 Provider 投影仍可读取；清理不误落盘无关投影。
- 错误：隐藏异常登记后允许删除档案；不可读文件按“不存在”清理；重新关联一个入口时批量覆盖其他漂移入口。

## 6. 必需测试及断言点

- `connection_reference_tests`：四状态/安全名称、只读幂等、清理/备份恢复、旧投影成对保留、会话过期、普通保存保护、两种认证、继承隔离、环境变更、免重写和失败回滚。
- `transaction_service::tests`：排队后目标重现、同目标新准备使已消费但仍排队的旧请求失效；断言原偏好、目标和备份数不变。
- `cli_profile_catalog`、`connection_service_tests`、`provider_service`、协调事务及三个路径/工作流集成目标覆盖直接消费者、未知字段、路径拒绝、精确回滚和 `ROLLBACK_INCOMPLETE`。
- typed service/DTO、`useConnections`、处理对话框和三个页面回归：缺少投影/读取失败不显示普通关联，明确确认、busy、防晚响应、冲突后保留草稿、导航定位和焦点。
- 最低充分范围按[验证规范](../testing/verification.md)选择；实际 CLI 可执行文件契约、原生安装/发布不由这些检查推断成功。

## 7. 错误与正确做法

错误：`globalBindings` 先过滤不存在的 Provider，再用过滤结果判断档案能否删除。

正确：登记始终参与保护，健康投影单独展示；用户确认清理后才从持久登记移除。

错误：入口消费时立即删除 token，排队期间的新准备只能使尚未调用的 token 失效。

正确：保留已消费会话身份，锁内和写前验证它仍属于当前目标的有效会话；新准备替换后旧请求拒绝写入。
