# 发布实施计划

v0.6.0 发布与线上验收已完成。`npm run check` 与无 updater 签名变量的 `npm run build` 均退出 0；本地证据见 [validation.md](validation.md)，候选、Run、Draft/公开审计和历史清理见 [release-evidence.md](release-evidence.md)。收尾按证据提交、任务归档、会话日志、最终普通推送核验的顺序执行，实际 Git 结果以收尾命令和最终交付为准。

只读预检：线上 Latest v0.5.6；GitHub 默认分支 main；当前 main 已配置 origin/refs/heads/main；有仓库 push 权限；两项 Tauri 签名 Secret 名称存在；release.yml 最近 Run 全为已完成，无活动候选。未读取任何 Secret 值，未触发远端构建。

1. [x] 只读预检远端 Latest、Run 队列和签名 Secret 名称；选严格更高版本。
2. [x] 同步固定六文件版本与最终中文说明，验证发布请求。
3. [x] 安全隔离环境执行完整检查和无 updater 签名变量的普通构建，记录实际产物路径、大小、时间及 SHA-256。
4. [x] 完成产品与规范提交，普通推送已配置 main 并核验候选 SHA。
5. [x] 生产服务派发唯一 release.yml Run，监控原 Run并保留真实故障。
6. [x] 审计 Draft、说明、三个资产、双平台 manifest 与签名关联，进行独立公钥验签。
7. [x] 按既有发布授权公开审计通过的同一 Release；验证 Latest、tag、下载和历史清理。
8. [x] 记录发布证据和未执行的安装/升级场景；相关父子任务进入统一收尾。

最终交付门禁：先归档发布子任务与相关父任务，记录会话日志，再普通推送 `origin/main`；以实际 `HEAD`、上游和远端 `refs/heads/main` 的一致性核验完成 Git 交付。

遵循 .trellis/spec/release/publishing.md。仅出现真实权限或必须用户手动操作的阻塞时，按通知规则请求具体介入，不重复索取已获授权。
