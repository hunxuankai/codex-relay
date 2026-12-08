# CLI Profile 认证方式回填修复设计

## 边界与数据流

`list_cli_profiles → CliProfilesView → authMode prop → ConnectionBindingPanel` 提供当前有效方式；`list_connection_profiles → useConnections → cliBindings` 提供关联选择和历史方式。关联表单是编辑草稿，不能以历史方式覆盖已解析的实际配置，也不能在用户编辑后覆盖草稿。

- `CliProfilesView` 保持页面编排，只传递现有安全 DTO。
- `ConnectionBindingPanel` 继续拥有局部选择、草稿状态与显式保存动作。
- `ProfileAuthModeSelect` 继续只负责方式选择与事件，不增加新控件或视觉布局。
- `useConnections` 继续拥有读取序列、事件刷新与保存排队，不改公共协议。

## 状态同步

1. 回填顺序改为 `实际 authMode → binding.authMode → bearerToken`。
2. 目标身份（target/kind）变化单独负责清空草稿和刷新关联；认证扫描结果变化不再重置 dirty。
3. 监听关联目录与实际方式，在未编辑时统一回填；dirty 时保留用户全部选择。
4. 保存仍发送局部草稿中的认证方式；后端原有指纹、事务和冲突保护继续生效。读取不自动转换、写入或修复存储。

## 兼容与权衡

只修正前端回填优先级和刷新行为，不修改 v5/v6 迁移、Rust 认证解析和配置渲染。实际方式缺失时继续使用已有绑定；后端仍负责拒绝无效或漂移的保存。无需新增共享抽象、依赖或组件。

## 验证与回滚

组件测试 mock typed Tauri service，真实挂载表单并检查公开选择、可见说明和提交参数；页面测试验证扫描结果确实传到表单。双向模式、晚响应、草稿、目标重置、全局关联与失败保存为必要边界。代码范围局限前端状态，使用受影响测试、`npm run typecheck` 和差异/敏感信息检查，不触发全仓或 Rust 构建。回滚对应组件改动即可，无数据迁移。
