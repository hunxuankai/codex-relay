# 打包验证记录

基于 `main` 的 `4ecad76cf9adda3568adee818304c2640a931924`（包含右下角浮层通知中心改动 `d58b163`）。未改动应用代码、依赖或打包配置。

使用成对临时路径覆盖（`CODEX_RELAY_CODEX_HOME`、`CODEX_RELAY_APP_DATA_DIR`）。Rust 开发环境预检（`npm run check:rust-dev-env`）通过，Cargo 并发设为 `CARGO_BUILD_JOBS=2`。按 NSIS 规范先执行 `npm run check`，再执行 `npm run build`。

- check start: `2026-12-15T00:18:12.5922028+08:00`
- check end: `2026-12-15T00:22:32.0468153+08:00` (`exit=0`, `duration=259.5s`)
- build start: `2026-12-15T00:23:37.3279352+08:00`
- build end: `2026-12-15T00:27:40.0725426+08:00` (`exit=0`, `duration=242.7s`)

检查统计：Trellis 8 项、前端 Vitest 72 文件 / 454 项、发布控制台 Vitest 17 文件 / 107 项、Rust workspace 564 项通过（按默认设置忽略 4 项，涉及显式临时 CLI 测试、控制台探测子进程入口和生产进程后端全量测试）。前端构建提示部分压缩分块超过 500 kB。

## Windows x64 构建产物

- `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe`
  - 大小：`21987840` 字节
  - 写入时间（UTC）：`2026-12-14T16:27:40.0387260Z`
  - 文件与产品版本：`0.7.0` / `0.7.0`
  - 签名状态：`NotSigned`
  - SHA-256：`8E42401C5868A00D9D66F1D54108F06E6EF9B215DAC3732899AAA32F790737DE`
- `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe`
  - 大小：`5217111` 字节
  - 写入时间（UTC）：`2026-12-14T16:27:39.9788657Z`
  - 文件与产品版本：`0.7.0` / `0.7.0`
  - 签名状态：`NotSigned`
  - SHA-256：`2B2BC670AC0CC594306341189237892844CAA3C09EDE68686CA530CF0DB1A3B2`

本地日志与校验清单保存在 Git 忽略目录 `artifacts/package-4ecad76/`（未向 `artifacts/` 复制安装包副本）。本轮仅执行本地构建与校验，未运行安装器，未验证真实安装、升级、卸载或签名，未公开发布。
