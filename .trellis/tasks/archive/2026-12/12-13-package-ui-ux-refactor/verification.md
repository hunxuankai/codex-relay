# 打包记录

- 源码基线：`ea5ccb5e0987580a61f03673316ceade7d864efa`（包含 UI/UX 与视觉重构提交 `8f8cf72`）；版本 `0.7.0`。
- 工具链：`rustc 1.97.1 (8bab26f4f 2026-07-14)`、`clippy 0.1.97 (8bab26f4f6 2026-07-14)`。
- 环境：`main` 代码树干净，无运行中 `CodexRelay` 进程锁住构建目标；D 盘可用 `133.87 GiB`。
- 验证范围：面向用户的 Windows 本地安装包，按 `.trellis/spec/release/tauri-nsis.md` 执行完整门禁 `npm run check`，随后执行普通构建 `npm run build`；构建生成与签名、安装/升级验证分开记录。

## 全量检查

`npm run check` 退出 `0`：
- Trellis 脚本测试：8 项通过（`Ran 8 tests in 0.436s`）。
- 前端主入口（`npm run typecheck` + `npm run test`）：类型检查通过，70 个测试文件 / 423 条测试通过。
- 发布控制台入口（`npm run typecheck:release-console` + `npm run test:release-console`）：类型检查通过，17 个测试文件 / 107 条测试通过（与主入口存在既有重复覆盖，不合并去重计数）。
- Rust 检查（`check:rust:deps`、`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features -- -D warnings`、`cargo test --workspace`）：全部通过，workspace 23 个测试套件累计 545 项通过、0 项失败、4 项默认忽略（自检原生窗口夹具、2 项可选真实 CLI 契约测试、1 项递归全检慢测试）。

完整日志保存在 Git 忽略目录 `artifacts/package-ui-ux-refactor-20261213/check.log`。

## 普通构建

`2026-12-13 17:22:22 +08:00` 启动 `npm run build`，退出 `0`：
- Vite 生产前端构建：1786 模块构建完成（9.79s），保留既有 VueUse 注释位置与 500 kB chunk 体积警告，未修改依赖或打包配置。
- Rust Release 优化编译与 NSIS 打包完成（1m 55s），生成 1 份 NSIS 安装包。
- 构建日志保存在 `artifacts/package-ui-ux-refactor-20261213/build.log`，开始时间记录在 `artifacts/package-ui-ux-refactor-20261213/build-started.txt`。

## 实际产物

以下文件均于 `2026-12-13 17:24:44 +08:00` 写入（晚于本轮构建开始时间 `17:22:22 +08:00`），PE `FileVersion` / `ProductVersion` 均为 `0.7.0`，`Get-AuthenticodeSignature` 均为 `NotSigned`：

| 绝对路径 | 字节 | SHA-256 |
| --- | --- | --- |
| D:/Kai/Project/unifyProject/codex-relay/src-tauri/target/release/CodexRelay.exe | 21592064 | 0102843aff34bcdb732e27589e6bd9ffa0dfa4a0f0560caed588ac626afa2879 |
| D:/Kai/Project/unifyProject/codex-relay/src-tauri/target/release/bundle/nsis/Codex Relay_0.7.0_x64-setup.exe | 5141455 | 6e19511c45e4ab2d0a8d5b2bf754e17e5e0cfdfcd581ecc460387f93f0710c87 |
| D:/Kai/Project/unifyProject/codex-relay/artifacts/package-ui-ux-refactor-20261213/CodexRelay_0.7.0_x64-setup.exe | 5141455 | 6e19511c45e4ab2d0a8d5b2bf754e17e5e0cfdfcd581ecc460387f93f0710c87 |

交付副本与原始 NSIS 安装包 SHA-256 一致；机器清单位于 `artifacts/package-ui-ux-refactor-20261213/artifacts.json`，校验文件位于 `artifacts/package-ui-ux-refactor-20261213/SHA256SUMS.txt`（均在 Git 忽略目录）。

## 验证边界与规范判断

- 本次仅执行本地构建与产物核对，未改动任何运行时代码、版本号、依赖、安装器脚本或发布配置，无需更新 `.trellis/spec/`。
- 未执行真实安装、升级、卸载、UAC、原生窗口或系统托盘人工验收，未访问真实 `.codex` 与 `%LOCALAPPDATA%\CodexRelay`。
- 未发布 GitHub Release / Tag，未生成 updater `.sig` / `latest.json`；所有产物签名状态为 `NotSigned`，不声明为已签名发布者。
