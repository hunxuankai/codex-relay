# 设计：分组启动 Profile 应用与命令复制

## 共同契约

本子任务遵循[总设计](../12-08-connection-model-groups/design.md)的数据所有权、公开边界、事务与迁移契约，以下为具体实施边界。用户已明确授权实施，当前进入集成检查。

## 服务与数据流

复用子任务 1 的事务协调和子任务 2 的结果版本。分组准备返回有期限计划，应用核对全部目标并一次完成或验证补偿。受管组使用独立专用凭据变量；原生文件只固定连接路由、凭据引用及初始模型，保留其他配置层语义。持久化组快照与来源版本属于私有元数据。

## 受影响文件范围

src-tauri/crates/codex-relay-core/src/services/cli_profile_service 及新增组应用/命令服务、models/、事务动态文件资源；src-tauri/src/commands 和监控/备份注册；src/types、services/tauri.ts、CLI 分组 composable/卡片/页面及关于说明。

## 失败与保留

所有受管写入使用 TransactionService 共享锁和相应文件/原生暂存、指纹、备份、回读与可验证恢复；无法验证时明确报告，不能输出秘密。未知配置不覆盖，外部漂移不强制修复。没有当前证据时不声明事务、模型兼容或运行成功。
