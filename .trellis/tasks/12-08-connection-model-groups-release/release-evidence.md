# v0.6.0 发布证据

## 候选与远端工作流

- 发布前公开 Latest 为 `v0.5.6`；目标 `v0.6.0` 严格更高，固定六文件版本和最终简体中文说明已通过本地发布请求校验。
- 候选提交：`40c7e6912d33d1e19158a4655995ba630b403181`。普通推送后的本地 `HEAD`、`origin/main` 和远端 `main` 一致。
- 唯一 `release.yml` Run：[48009118451](https://github.com/hunxuankai/codex-relay/actions/runs/48009118451)，候选 SHA 一致，`completed/success`。UTC `2026-12-08T07:15:50Z` 创建并开始，`07:26:37Z` 完成；完整检查和 Draft 构建步骤均成功。
- Run 状态、前后 Release/tag 清单和资产摘要保存在本地忽略目录 `artifacts/connection-groups-validation/`，其中不记录签名私钥或密码。

## Draft 与签名

- Draft Release ID `473370510`，tag `v0.6.0`，目标提交为候选 SHA；发布前状态 `draft=true`、`prerelease=false`。生产 `DraftAuditService` 对同一 Draft、最终说明、三项资产、manifest 与签名关联审计通过。
- 三项 GitHub 资产大小和 SHA-256 与 Draft 审计一致：

| 资产 | GitHub ID | 字节 | GitHub 最后更新 UTC | SHA-256 |
| --- | ---: | ---: | --- | --- |
| `Codex.Relay_0.6.0_x64-setup.exe` | 849289137 | 5007372 | `2026-12-08T07:26:28Z` | `f06fd0068c8f149b1d76652e02e1b4854f604c73998877b569abed175fc8293b` |
| `Codex.Relay_0.6.0_x64-setup.exe.sig` | 849289210 | 424 | `2026-12-08T07:26:29Z` | `95541bcb913470b6cf3260936942c5ccb261ee538063bab577c6db86cdd515bb` |
| `latest.json` | 849289278 | 3043 | `2026-12-08T07:26:30Z` | `a749b63666a403790a344ccc5a2eb0b6f0f15d53e79c3aaf63762a6e1b024c51` |

匿名下载的上述三项文件实际保存在 `D:\Kai\Project\unifyProject\codex-relay\artifacts\connection-groups-validation\public-assets\`，按表中资产名命名；本机完整路径、远端 URL、大小及哈希另存 `public-online-proof.json`。

- 独立 Python/Ed25519 公钥验签器验证了仓库公开公钥与实际安装器的 updater 签名和可信注释签名；变更安装器内容、变更可信注释两种负向对照均被拒绝。验签摘要见 `artifacts/connection-groups-validation/signature-proof.json`。
- Windows Authenticode 未执行验证；发布说明准确提示本版未使用 Authenticode，可能显示“未知发布者”。

## 正式发布与在线核验

- 按既有发布授权，生产 `GithubReleaseService::publish_release` 在重新审计 Draft 后公开同一 Release ID `473370510`，tag `v0.6.0`。公开时间：`2026-12-08T07:43:40Z`。
- `verify_published_release` 对公开 Release、tag、说明、manifest 和三项资产重审通过，结果与 Draft 证据相同。
- 匿名 GitHub API 检查 `releases/latest` 返回 `v0.6.0`、`draft=false`、`prerelease=false`、候选目标提交一致。匿名下载三项公开资产后逐一核验大小和 SHA-256，全部与 Draft 一致；Latest 下载与按 tag 下载的 `latest.json` 字节一致，版本 `0.6.0`、说明与 manifest notes 相同。两项 Windows 平台均指向本次安装器 asset API，内联签名一致。
- 按 updater 下载语义匿名请求 asset API，并设置 `Accept: application/octet-stream`，取得安装器 5007372 字节，SHA-256 与 Draft 相同，摘要见 `updater-public-proof.json`。
- 公开 Release 页面列出三项预期资产。完整验签结果和公开审计存于上述本地忽略证据目录。

## 历史清理

- 正式 `release` 事件触发唯一清理 Run：[48013123185](https://github.com/hunxuankai/codex-relay/actions/runs/48013123185)，对应 `v0.6.0`、候选 SHA 一致，UTC `07:43:41Z` 创建、`07:43:50Z` 完成，结论 `success`。
- 清理前公开 Release/tag 清单分别只有历史 `v0.5.6`；清理后 `gh release list` 只列出正式 Latest `v0.6.0`，远端 tags 列表只包含 `v0.6.0`。Release 清理未涉及本机 Codex/Relay 用户数据。

## 未执行场景

未执行 Windows 安装、UAC、应用内升级、自动重启、卸载、Windows Authenticode 或真实 Provider 推理。发布、托管与 updater 签名证据不代表这些行为已经验证成功。

## 收尾范围

产品与规范代码已在候选提交前通过集成门禁，后续只补任务记录、归档和会话日志，不改变发布二进制输入，因此按验证规范复用既有成功全量与普通构建证据；本轮重新核对其日志及产物 SHA-256 均一致。当前本地与远端仅有 `main`，仅一个工作树，无待合并开发分支。归档后继续普通推送已配置的 `origin/main` 并核对本地、跟踪分支与远端 SHA；发布 tag 保持指向原候选。

`trellis-update-spec` 复核：功能、安全、事务与异步契约已在候选提交中沉淀，本轮发布操作未产生新的运行时契约；一次性 Run、资产和发布结果仅保留在本任务。文档收尾按 `trellis-check` 检查 JSON、内容、凭据模式和归档后的相对引用；不重复运行无输入变化的代码门禁。
