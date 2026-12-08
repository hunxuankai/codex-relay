# v0.7.0 发布证据

## 候选与远端验证

- 最终候选：`22d42d2462f39231e72d5a8687bcc793520681a9`，来自已同步的 main。
- 成功 Run：[48063955086](https://github.com/hunxuankai/codex-relay/actions/runs/48063955086)；`completed/success`。
- UTC 创建/开始 `2026-12-08T12:51:29Z` / `2026-12-08T12:51:29Z`，最后更新 `2026-12-08T13:06:38Z`。
- 首轮候选 e917afc 的 Run 48058265184 在 CI Clippy 失败，Draft 构建 skipped。没有重跑失败提交；修复与 Rust 1.100 门禁记录见 validation.md。

## Draft、资产与签名

- Draft Release ID `473749171`，tag `v0.7.0`，目标提交精确等于最终候选。生产 DraftAuditService 对说明、三个资产、双平台清单与签名关联通过。
- 独立公钥验签验证 ED 预哈希消息与可信注释签名；篡改消息/注释均拒绝。没有读取签名私钥或密码。

| GitHub 资产 | ID | 字节 | SHA-256 |
| --- | ---: | ---: | --- |
| Codex.Relay_0.7.0_x64-setup.exe | 850503018 | 5034582 | `ad2760e503bc347b4538b0c4bfee7391faaafbbfc6de725f74a70695e7647709` |
| Codex.Relay_0.7.0_x64-setup.exe.sig | 850503058 | 424 | `ca297c22336bebe9dd5cd87a78605725b0964c6bef62c3ba739de382a9c92657` |
| latest.json | 850503139 | 3112 | `0ac06e4f6334edeb8267590aa6568cb9302252b5cd2b0ac9e1eb5ffe3cf64da4` |

## 公开与历史保留

- 公开同一 Release ID `473749171`，UTC `2026-12-08T13:15:34Z`，`draft=false`、`prerelease=false`；线上 Latest 为 v0.7.0。
- 公开后的生产 verify_published_release 对同一资产身份/哈希/说明/manifest 审计通过。
- 清理 Run [48068206361](https://github.com/hunxuankai/codex-relay/actions/runs/48068206361) completed/success；清理前只有 v0.6.0，清理后仅 v0.7.0 的 Release/tag 和三项资产，未操作本地用户数据。
- 原始审计和前后列表在本机忽略目录 artifacts/cli-auth-release。公开直连核验于 UTC `2026-12-08T13:20:34.661913+00:00` 完成：固定 Latest 与版本清单字节一致，说明一致，双平台实际下载字节/SHA-256 与审计安装器一致，tag commit 等于候选。

## 本地验证及限制

等价顺序全量检查通过：Trellis、前端 348 项、控制台 107 项、两套类型、依赖图、workspace fmt/Clippy/tests。Rust 1.100 最终 509 项通过/3 忽略，普通 Release/NSIS 构建成功，详见 validation.md。
未执行 Windows 安装、UAC、应用内升级、自动重启、卸载或 Authenticode。updater 公钥验签不等于 Windows 发布者签名，安装器仍可能显示未知发布者。
本地及两轮 Rust100 验证临时空目录已清理并验证不存在；构建与公开下载证据保留在忽略目录。

## 发布结论

已发布 [Codex Relay v0.7.0](https://github.com/hunxuankai/codex-relay/releases/tag/v0.7.0)，签名资产与公开端点验收完成。最后的 Git 证据提交、归档及日志按工作流收尾，最终推送哈希以会话交付核验为准。
