# 配置事务安全

## 适用操作

Provider 创建、编辑、删除、列表排序、地址与密钥管理、Fast 更新、普通切换和备份恢复都必须经过 `TransactionService`。command、托盘、Vue 层和单个配置服务不得绕过它直接修改受管文件。

CLI Profile 用户变量写入同样使用该服务和共享锁，但注册表事务的隔离、暂存与回滚不同于文件事务；见 [CLI Profile 环境变量凭据](profile-environment-credentials.md)。下文的文件快照流程不得用于环境变量明文。

引用清理即使只写偏好，也必须在锁内、写前及写后验证独立目标仍缺失；显式重新关联只拥有当前目标。处理会话、兼容投影及提交前环境验证边界见[引用处理契约](../project/connection-reference-consistency.md)。

连接档案同步与 CLI Profile 创建/删除扩展为四文件、明确受管 Profile 和必要的 KTM 用户变量协调事务。
普通 Provider 操作也必须包含已有绑定的动态快照；`profilesExisted` 为 true 而缺少 `profiles.json` 时拒绝恢复。
旧 `modelGroups` 快照在一般事务中保留；删除其关联的 Profile、连接档案或 Provider 时，事务按目标清理引用。
不得遍历并接管未关联文件，提交前再次核对外部共享引用和系统同名变量。完整契约及回归点见
[连接档案与 CLI Profiles](../project/connection-cli-profiles.md)。

## 强制顺序

1. 获取应用级共享异步写锁。
2. 重新读取所有受管文件和存在状态。
3. 计算 SHA-256 指纹并与编辑基线比较；不一致立即返回冲突。
4. 记录事务标记和开始快照，创建统一事务备份。
5. 在内存生成全部目标内容并做基础校验。
6. 正式写入前再次确认外部修改基线。
7. 在目标同目录写唯一临时文件，写完并刷新缓冲区。
8. 按文件类型解析临时内容。
9. 替换正式文件并重新读取。
10. 验证操作业务不变量；成功后移除事务标记并返回新指纹。

## 格式与保留

- `config.toml` 使用 `toml_edit::DocumentMut` 局部修改，保留注释、未知字段、其他 Provider、MCP、features、sandbox 和 profiles。
- Fast 开启写顶层 `service_tier="fast"` 并单向确保 `features.fast_mode=true`；关闭只删除 `service_tier`。不得因关闭 Fast 重写或删除 feature gate。
- 目标无默认模型时保留现有顶层 `model`。
- JSON 使用两空格缩进和末尾换行；保留无关 Provider 条目；旧密钥 v1/v2 与偏好 v1—v6 只读迁移，仅在成功用户事务分别写 v3/v7。
- `metadata.json` 不含密钥，但原文件快照可能含明文密钥。

## 回滚契约

任一阶段失败后，按事务开始状态恢复所有已触及文件：原先存在则写回精确字节，原先不存在则删除事务新建文件。恢复后必须重新读取并比较原字节和存在状态。

| 结果 | 允许的用户消息 |
|---|---|
| 所有文件恢复且验证成功 | 可以说明原配置已恢复 |
| 任一写回、删除或验证失败 | 必须返回 `ROLLBACK_INCOMPLETE`，不得声称未造成更改 |

回滚失败时保留事务标记和备份入口。

## 损坏文件

- `config.toml` 损坏：不修改。
- `providers.json` 损坏：先保存带时间/标识的损坏副本，再返回 `INVALID_PROVIDER_SECRETS`；不得覆盖为空结构。
- 备份目录名必须防路径穿越，元数据和所需快照必须先验证。查看备份文件时只能接受固定
  文件枚举，并在打开前规范化根目录、备份目录和目标文件，拒绝目录外路径与非普通文件。

## 必测行为

临时 TOML/JSON 无效、config/auth/preferences 写失败、Fast 写后不变量、切换时目标 Provider 与认证一致、替换后验证失败、回滚失败、并发事务、外部修改冲突、旧版备份恢复、未知 TOML 保留和原始字节/存在状态恢复。
