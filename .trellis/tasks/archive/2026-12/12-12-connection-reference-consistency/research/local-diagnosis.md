# 本机引用不一致调查

## 授权与方法

用户于 2026-12-12 明确要求读取本地文件并查明原因。本次仅执行一次性只读诊断，解析所需 TOML/JSON 后输出结构摘要和布尔比较，不运行开发应用或测试，不修改真实配置，不复制原文件到任务或 fixture。

已核对进程安装位置为 `D:\Program Files\Codex Relay\CodexRelay.exe`；当前终端没有 Relay 根目录覆盖或 CODEX_HOME。结合用户截图中显示的配置根，本次检查默认 Codex Home 与默认 Relay 数据根。未提取正在运行进程的环境块，因此不把终端环境单独当作应用配置根的绝对证明。

没有读取当前 auth.json、providers.json 或 Windows 用户/系统环境变量值；CLI 配置文件中的 Token 仅留在解析过程内存，不输出、不比较、不保存。

## 当前证据

| 来源 | 观察 |
| --- | --- |
| `%USERPROFILE%\.codex\config.toml` | 可解析，实际有 4 个 Provider：anyrouter、wh、bucketrun、agentrouter；没有 qiandao，当前 Provider 为 wh |
| `%LOCALAPPDATA%\CodexRelay\provider-preferences.json` | v7，可解析，保存 5 条 globalBindings；上述 4 条对应现存 Provider，另有 qiandao → qiandao 的旧绑定，档案名称为 Qian Dao |
| `%USERPROFILE%\.codex\qiandao.config.toml` | 文件存在且可解析，自带 qiandao Provider，URL 与绑定地址相同；实际包含配置内 Token 字段，不含 env_key 字段 |
| 保存的 CLI qiandao 绑定 | authMode=envKey，登记了变量与 Profile 指纹；与当前文件实际认证方式不一致，原字节 SHA-256 与登记值不同，换行规范化后也不同 |
| 保存的 CLI test 绑定 | 连接档案存在，但 test.config.toml 不存在 |

对本次实际读取文件在各只读诊断末尾重新比较了原始字节，均未变化。此检查证明相应观察窗口内一致，不代表对运行中应用取得了原子快照，也不代表之后不会发生用户修改。

当前三个主要文件的核验信息仅含非秘密摘要：

| 文件 | 字节数 | SHA-256 |
| --- | --- | --- |
| config.toml | 17604 | f4ffccd30f95e9ebef4d514783377a07d460dc17c52382dd29129f2d1f48e762 |
| provider-preferences.json | 9992 | a35f6f39a99f07ba487ce7ac42184f17c2113347ce4a91e1ac0c51abfe19c0fd |
| qiandao.config.toml | 574 | a9a881071a124d5822b334b077adab81741cc1c03c0182cef489cec89f85f79a |

## 历史覆盖

只读检查现存的 20 个备份目录，读取 metadata.json、备份 config.toml 和 provider-preferences.json；未读取秘密快照或 profiles.json。

- 最早保留快照时间为 2026-12-09 04:43:16 UTC（北京时间 12:43:16），操作为 update_provider。
- 最晚保留快照时间为 2026-12-12 08:14:29 UTC（北京时间 16:14:29），操作为 delete_provider，目标不是 qiandao。
- 20 份快照全部同时满足“qiandao 全局 Provider 不存在”和“qiandao 全局绑定仍在”。
- 因没有覆盖从正常状态到异常状态的转折点，不能确定最初是手动修改、旧版本缺陷、外部工具还是恢复过程造成。修改时间不能单独证明责任操作。

## 代码证据与因果链

1. `src/views/ConnectionsView.vue:134` 的 references() 直接枚举 globalBindings/cliBindings；没有实际目标状态，也没有区分登记关联与可同步关联。
2. `src-tauri/crates/codex-relay-core/src/services/connection_service.rs:98` 返回保存的 globalBindings；ConnectionList 没有完整性投影。
3. `src-tauri/crates/codex-relay-core/src/services/provider_service.rs:1614` 的全局列表只来自 config.toml 的 Provider；`config_service.rs:53` 列举真实表项。
4. `connection_state.rs:40` 读取配置与偏好后执行 hydrate；`connection_store.rs:7` 只给现存旧 Provider 补全兼容绑定，不清除、标记历史绑定。
5. `connection_service.rs:1076` 删除档案时检查全部登记绑定，因此目标消失的旧记录也继续占用档案；目前没有单独解除旧绑定的命令。
6. `connection_state.rs:227` 对未变化的绑定跳过同步；真正改动共享 URL/Key 时核对旧目标，缺失全局 Provider 返回冲突。`connection_state.rs:290` 和 `:497` 对 CLI 指纹不符返回冲突。刷新基线不能消除这些业务冲突。
7. `components/connections/ConnectionBindingPanel.vue` 当前只看绑定和档案存在性；savedSummary 可在实际配置已漂移时仍显示“已关联”。
8. `provider_service.rs:1072` 当前正常删除路径会删除目标自身 global binding；仍有其他入口使用同 ID 旧档案时会拒绝删除。现有实现可解释本次残留如何被持续保留，不能证明它最初由当前删除路径产生。

因此本机问题已经排除“只是 Provider 显示名称不同”：全局目标确实缺失。直接缺陷是将历史登记关系无条件投影为当前引用，并缺少异常治理入口。同机另外两条异常说明该问题跨全局/CLI 两类目标。

## 既有行为证据与设计限制

- `.trellis/spec/project/connection-cli-profiles.md` 明确要求读取不写回，无关操作不接管/解除漂移引用，真正同步时保持冲突保护。
- `connection_service_tests.rs:454` 和 `:534` 既有测试描述无关创建应保留外部全局/CLI 漂移，并让真正触及这些引用的共享值保存失败。本轮仅阅读测试，未运行，不报告为新验证通过。
- `.trellis/spec/project/desktop-provider-interactions.md` 对旧同 ID 档案删除有明确契约；通用引用修复不应顺手改成全新的 Provider/档案生命周期策略。
- `provider_secret_service.rs:334` 写入时排除 projected_providers；只写回 hydrate 后的 preferences 可能造成旧档案只补元数据而未成对补 Key。清理事务应从磁盘原始存储生成有限变更，不能直接序列化整个补全状态。
- 同一个 hydrate 过程会为满足条件的现存 Provider 补回缺少的全局绑定。因此“解除仍存在的全局 Provider 的共享关联”不能只删 map 项，还涉及独立 Key 承接与显式非共享状态；与确认已缺失的全局目标清理有不同契约。

## 未证实事项

- qiandao Profile 实际 Token 是否等于连接档案选中的 Key；本次无需读取或比较真实秘密。
- 任何已运行 Codex 进程的实际配置、网络请求或可用性；本次没有执行 Codex 或联系 Provider。
- qiandao 全局 Provider 最初何时、由谁移除；现存备份覆盖不足。
