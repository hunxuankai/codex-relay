# 发布设计

采用仓库现有发布指南。源 main、目标 v0.7.0、基准公开 v0.6.0；目标六文件为 package.json、package-lock.json、两个 Cargo.toml、Cargo.lock、.github/release-notes.md。版本变更使用局部文本替换，依赖不升级。

本地检查以成对安全临时 Relay 覆盖运行。当前可用内存约 5 GiB，上一任务并行编译时前端默认超时曾争用；按 verification.md 使用 maxWorkers=1 与 CARGO_BUILD_JOBS=2 等价顺序全量，保留默认项目配置与生产超时。

远端操作复用生产 SystemGhBackend / DraftAuditService / GithubReleaseService，通过本机忽略目录内一次性调用器执行；不走会丢弃本轮路径覆盖的 GUI 本地管线。只派发一个候选 Run，审计完成后按用户“发布更新”授权公开同一 Release ID，并验证下载、Latest 与 cleanup。

签名验证复用前次本机 minisign 独立验证器，先核对公开样本与篡改拒绝；真正安装/UAC/升级另记未验证。
