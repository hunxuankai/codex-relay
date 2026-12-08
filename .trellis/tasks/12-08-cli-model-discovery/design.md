# 设计：CLI 模型批量获取与模型集合分组

## 共同契约

本子任务遵循[总设计](../12-08-connection-model-groups/design.md)的数据所有权、拟定公开边界、事务与迁移契约，以下为本子任务的具体实施边界。当前待审阅，未实施。

## 服务与数据流

新增 ModelDiscoveryService 和专用 HTTP 枚举边界，消费子任务 1 的版本化请求目标。网络期间不持共享写锁；每 Key 独立状态与安全结果归批次管理。分组属于发现结果投影，初次不承担启动 Profile 写入职责。成功空列表不能创建有模型选择的启动组。

## 受影响文件范围

src-tauri/crates/codex-relay-core/src/models/、services/ 的发现 DTO/服务/集合规则；infrastructure/ 下网络边界；src-tauri/src/commands、AppState；src/types、services/tauri.ts、CLI 发现 composable 与结果预览。

## 失败与保留

所有受管写入使用 TransactionService 共享锁和相应文件/原生暂存、指纹、备份、回读与可验证恢复；无法验证时明确报告，不能输出秘密。未知配置不覆盖，外部漂移不强制修复。没有当前证据时不声明事务、模型兼容或运行成功。
