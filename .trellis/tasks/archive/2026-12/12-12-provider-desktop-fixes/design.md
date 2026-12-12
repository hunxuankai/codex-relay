# 设计

- ProviderList 继续 emit reorder，useProviders 负责乐观顺序与权威刷新，Rust 原事务负责持久化。主窗口关闭 Tauri 原生拖放以允许 Windows HTML5 事件。
- ProviderService 删除时排除自身 global binding，仅阻止其他全局/CLI 对同 ID 档案的引用；不同 ID 的独立档案保留。
- ProvidersView 拥有删除目标及本次错误；ConfirmDialog 增加可选安全错误，失败保留、成功关闭，不污染当前详情。
- 自检仍本地运行 codex --version，Windows 使用 CREATE_NO_WINDOW；用户主动打开的 GUI 保持。
- 无 schema 变更，写入仍走完整事务与备份恢复。
