# v0.6.0 发布候选验证

## 本地门禁

本轮形成实际发布候选，按 `testing/verification.md` 和 `release/publishing.md` 执行全量门禁。
命令使用成对 Relay 临时覆盖；文件测试使用 `AppPaths::for_test`，HTTP 使用本机回环与明确假 Key。

- `npm run check`：退出码 0。Trellis 8 项；主前端 63 文件 / 342 项；发布控制台前端 17 文件 / 107 项；两套类型检查、依赖图、Rust fmt 和 workspace 严格 Clippy 全部通过。
- Rust workspace：主应用 45 项；core 254 项通过、1 项既有忽略；连接/发现/路径/Provider 集成共 16 项；发布控制台各套件均通过。未执行的忽略测试不算通过。
- `npm run build`：移除当前进程的两项 updater 签名环境变量后执行，退出码 0。Release Rust 构建约 2 分 43 秒，前端约 11 秒。
- 构建保留两类提示：依赖中的 PURE 注释位置，以及前端 JS chunk 超过 500 kB；未更改门禁或屏蔽提示。
- `git diff --check`：退出码 0；仓库 autocrlf 的 LF/CRLF 提示不属于空白错误。

同一任务的最终成功日志保存在未跟踪的 `artifacts/connection-groups-validation/`：

| 日志 | SHA-256 |
| --- | --- |
| `check.log` | `7a5d27ca59b42bccb47a127a087ef6a2035dd5007566fdd52e26be0ec8907edc` |
| `build.log` | `26c67a7e06b5db0655f99c918aa76d6e88dc9546b113d38e72edb8d1cb4db3d9` |

全量检查后产品输入未变化，续接、记录与归档不重复执行全量。远端仍必须为实际候选生成独立产物。

## 本地普通产物

| 实际绝对路径 | 大小（字节） | 最后写入 UTC | SHA-256 |
| --- | ---: | --- | --- |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe` | 20806144 | `2026-12-08T06:44:52.6129142Z` | `927bee414931c1d180dccc1eae816aaffb2e3cf34907eae08cfc0c29c1f208fb` |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.6.0_x64-setup.exe` | 4986709 | `2026-12-08T06:44:52.5590872Z` | `300b56fb52759e849f1525119ce3d435b6883b3db872cf98d6f52ddc84c22a28` |

这些是普通构建证据，不是远端 updater 资产，也不证明安装、升级或签名成功。

## 审查与失败保留

- 最初 core 246 通过 / 3 失败 / 1 忽略；三个未完成恢复行为逐项取得红色后修复，最终全量覆盖 254 通过 / 1 忽略。
- 修复动态备份接管外部文件、普通事务遗漏 Profile 快照、必要快照缺失、首次绑定恢复残留变量、损坏当前 TOML 阻止恢复。
- 修复 v4 Astra ultra 兼容、提交前外部新增共享引用、旧 prepare 请求继续 apply，以及完成/取消竞态。
- 新测试首次编译因 DTO 无 Clone 失败后改用已有所有权；严格 Clippy 的 `unused_io_amount` 改用完整读取。成功重试不抹去首次诊断。
- 动态 `*.config.toml` 已被 `WatchedFileKind::Profiles` 分类，独立外部变更不会被四文件相同指纹错误抑制。

## 已知验证边界

未执行真实安装、UAC、应用内升级、自动重启、卸载或 Windows Authenticode。未使用真实用户配置或真实 Provider 推理。
远端 Run、Draft、公钥验签、公开端点和历史清理的完整记录见 [release-evidence.md](release-evidence.md)。
