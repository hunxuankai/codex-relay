# 设计：连接档案与配置关联自动同步

## 共同契约

本子任务遵循[总设计](../12-08-connection-model-groups/design.md)的数据所有权、拟定公开边界、事务与迁移契约，以下为本子任务的具体实施边界。当前待审阅，未实施。

## 服务与数据流

新增 ConnectionProfileService 与共享目标解析边界，扩展既有私有存储/绑定投影。Key 只在后端或专用短期管理器出现。全局模型目录不改变；CLI 绑定复用现有解析与环境变量保护。TransactionService 负责枚举全部引用、预检、锁和协调，不能靠逐个调用旧保存命令冒充整体事务。

## 受影响文件范围

src-tauri/crates/codex-relay-core/src/models/ 与 services/ 下档案、Provider、CLI、私有存储与事务相关模块；infrastructure/user_environment；src-tauri/src/commands、AppState/监控/备份清单；src/types、services/tauri.ts、全局/档案管理视图及 CLI 关联入口。最终实际清单在实施前根据搜索更新。

## 失败与保留

所有受管写入使用 TransactionService 共享锁和相应文件/原生暂存、指纹、备份、回读与可验证恢复；无法验证时明确报告，不能输出秘密。未知配置不覆盖，外部漂移不强制修复。没有当前证据时不声明事务、模型兼容或运行成功。
