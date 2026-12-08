## 更新内容

- CLI Profiles 现在可自动识别 `env_key` 和 `experimental_bearer_token`，更换 Key 时写入对应的环境变量或 Profile 配置，并支持手动切换认证方式。已有 Profile 保留原方式，不自动迁移。
- 新建模型分组 Profile 默认使用配置内 Token，也可选择 Windows 用户环境变量。配置内 Token 修改后可在原终端重新启动 Codex；已运行的 Codex 会话不会热更新。
- 从默认配置继承认证的 Profile，编辑时只影响当前入口；必要时建立局部 Provider 配置或专用变量，避免修改全局及其他 Profile。切换为 Token 保留旧变量，切回环境变量时避让已被占用的值。
- 连接档案同步、模型组命令校验和备份恢复支持混合认证方式。修复已关联 Profile 的 Key 编辑入口，继续由连接档案统一管理；改善连接档案卡片布局。
- 私有偏好升级为 v6，旧数据读取时不写入，显式保存前备份；增强 Token 字段脱敏、外部修改冲突检测与失败回滚。

## 更新方式

已安装 `v0.6.0` 的用户可在设置页点击“检查更新”，再选择“下载并安装”；也可从 GitHub Releases 手动下载安装器，更新到 `v0.7.0`。应用内下载会经过 Tauri updater 签名校验，安装阶段应用会退出，并可能请求 Windows 管理员权限。

## 注意事项

本版本未使用 Windows Authenticode，Windows 可能显示“未知发布者”。安装和升级不会删除 Codex 配置、Codex Relay 应用数据、日志或备份。

配置内 Token 以明文写入 Profile TOML 和相关事务备份；普通列表不显示密钥。环境变量更新后仍需刷新终端环境。私有偏好 v6 保存后，旧版本 Relay 可能无法读取，降级前请保留备份。
