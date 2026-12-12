# Windows 全局配置交互契约

## 1. 范围与触发条件

修改主窗口拖放、Provider 删除/连接引用、删除确认反馈或启动/文件监控的 CLI 自检时适用。

## 2. 签名

- `tauri.conf.json.app.windows[label=main].dragDropEnabled = false`。
- `ProviderList` 发出 `reorder(providerIds: string[])`，仍经 `useProviders` 和原排序事务保存。
- `ProviderService::delete_provider(provider_id, expected_files) -> ProviderMutationOutcome`。
- `ConfirmDialog.errorMessage?: string | null`：默认 null；只展示安全错误。
- `SystemCodexCommandProbe::probe(timeout_duration) -> CodexProbeResult`：生产调用三秒上限。

## 3. 契约

- Windows HTML5 拖放要求关闭 Tauri 原生拖放处理；主窗口没有文件拖入能力，不得恢复默认拦截。
  前端保留手柄、方向键、busy 禁用及同一完整 ID 排列；顺序仍由事务持久化。
- 删除 Provider 的同 ID 连接档案前，检查所有 CLI binding 及其他全局 binding；全局 key 等于
  目标 Provider 的自身 binding 随删除清理，不属于“其他入口”。不同 ID 的独立档案及其密钥保留。
  所有清理继续通过完整 TransactionService，当前生效 Provider 仍不能直接删除。
- 删除失败保留目标确认框和名称，在框内显示本次错误。关闭后不把已处理错误显示到右侧另一个
  Provider；新目标不显示旧错误，后续新操作错误仍可显示。busy 时动作自身也必须拒绝重复提交。
- 启动、文件变更和手动自检共用本地版本探测；Windows 子进程必须带 CREATE_NO_WINDOW
  （0x08000000），保留 stdout、退出码、kill_on_drop 和超时分类。不能用事后隐藏代替启动标记，
  不能隐藏用户主动打开的记事本或资源管理器。

## 4. 验证与错误矩阵

| 条件 | 结果 |
| --- | --- |
| 同 ID 档案仅目标自身引用 | 删除成功，清理自身引用/私有条目，备份可精确恢复 |
| 同 ID 档案仍有其他全局/CLI 引用 | CONNECTION_ENTRY_IN_USE，无文件变化及新备份 |
| 删除绑定独立档案的 Provider | 只移除目标，保留独立档案和 Key |
| 当前活动 Provider | ACTIVE_PROVIDER_DELETE_FORBIDDEN |
| 删除失败且右侧选中其他 Provider | 错误只在目标确认框；取消不留下详情错误 |
| GUI 无父控制台启动探测 | 探测子进程 GetConsoleWindow 返回空句柄 |
| CLI 缺失/超时 | Missing/TimedOut，扩展自检维持 warning 语义 |

## 5. 良好、基线与错误用例

良好：删除 B 的自身绑定不受 A 当前详情影响；A 显式复用 B 档案时仍拒绝删除 B。
基线：DOM 拖动及方向键都提交相同排序，不改变活动 Provider。
错误：对 global_bindings.values 无条件 any；确认框无条件关闭；后台 Command 未指定 Windows 标记。

## 6. 必需测试

- release-config 明确断言窗口设置，ProviderList/useProviders 覆盖拖放/键盘、持久化及失败恢复。
- provider_workflow 覆盖自身引用删除、其他全局/CLI保护、独立档案保留、活动禁止、未知 TOML
  保留及备份四文件字节恢复；相关连接测试及 path_safety 保持。
- ProvidersView/ConfirmDialog 验证错误定位、取消、新目标、成功重试、busy 及新错误展示；复核共享
  弹窗消费者，不能把当前详情切换成待删目标来掩盖归属问题。
- Windows 原生进程测试必须模拟无父控制台的 GUI 宿主，否则继承测试终端会掩盖闪窗。用
  GetConsoleWindow 查询实际窗口；CONOUT$ 可打开不足以证明窗口存在。独立夹具只运行测试
  executable，不运行用户 Codex，不访问真实配置，所有等待有界。合成 DOM 测试不等于原生拖放验收。

## 7. 错误与正确做法

错误：`global_bindings.values().any(|b| b.connection_id == provider_id)`。

正确：遍历 `(target, binding)`，只把 `target != provider_id` 且引用同一档案的项算作其他全局入口。

错误：只为主程序设置 GUI subsystem，认为其子进程也不会出现控制台。

正确：在版本探测启动前设置 Windows CREATE_NO_WINDOW，并在无父控制台宿主中验证子进程窗口。
