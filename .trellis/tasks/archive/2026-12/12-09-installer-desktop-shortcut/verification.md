# 验证记录

## 范围与检查选择

- 仅调整 NSIS 完成页的默认复选框状态，应用运行时、安装目录、升级和卸载代码均未改动。
- 复用现有安装器结构测试，补充类型检查、实际打包和生成脚本核对；不新增仅复述单个配置宏的测试。
- 本轮未准备公开发布候选，未变更全局配置、工具链或依赖，按 `testing/verification.md` 不运行全仓检查。

## 实施与审查

- 修改前模板未定义 `MUI_FINISHPAGE_SHOWREADME_NOTCHECKED`；修改后仅增加该定义。
- Context7 的 NSIS Modern UI 2 文档确认该定义使复用的 Show Readme 复选框默认不勾选。
- 生成的 `src-tauri/target/release/nsis/x64/installer.nsi` 已包含同一定义，位于 `MUI_PAGE_FINISH` 之前。
- `$(createDesktop)` 标签、`CreateOrUpdateDesktopShortcut` 回调和默认运行程序的定义保留。
- 规范已同步到 `.trellis/spec/release/tauri-nsis.md`；无需修改“关于”页，页面没有桌面快捷方式默认状态说明。

## 已执行检查

| 检查 | 结果 |
|---|---|
| `npx.cmd vitest run src/release-config.test.ts` | 退出 0，14 项通过 |
| `npm.cmd run typecheck` | 退出 0 |
| `npm.cmd run check:rust-dev-env` | 退出 0 |
| `npm.cmd run build` | 退出 0，Release 编译 3 分 22 秒，生成 x64 NSIS 安装包 |
| `git diff --check` | 通过 |
| 产物与生成脚本核对 | 路径、大小、写入时间、SHA-256 及未勾选定义已核验 |
| Git 路径与差异检查 | 受保护数据、认证文件、target 和本地产物未纳入提交；本轮差异不含密钥 |

## 构建输出

Vite 提示第三方 `@vueuse/core` 的 PURE 注释位置和大于 500 kB 的 chunk；构建仍以 0 退出，未改动依赖或打包配置来隐藏提示。

| 实际路径 | 字节数 | 最后写入时间（UTC） | SHA-256 |
|---|---:|---|---|
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe` | 21049344 | 2026-12-09T04:59:59.3009844Z | `55328BFA90EF562C2E04A59322E8D023BF01B7280138C046289DE025062E0124` |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe` | 5041809 | 2026-12-09T04:59:59.2373373Z | `78F0AB14C59A0F858D136E8414BD6B917E04844FFD8BE30731C8336594435B17` |

## 证据边界

未在宿主机执行安装器，也未执行隔离 Windows 完成页的真实 UI 验收。构建成功不代表安装、升级、卸载、签名或人工操作已验证；这些仍按后续发布流程分别取证。
