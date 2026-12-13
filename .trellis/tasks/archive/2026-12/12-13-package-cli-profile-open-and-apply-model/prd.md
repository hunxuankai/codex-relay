# 打包 CLI Profiles 打开配置与一键应用模型版 Windows 安装包

## 目标

将当前 `main` 基线（功能提交 `8ca247c`，格式修正提交 `cec79bb8b9f385b9c65764ab380600e76fb35399`）打包为本地 Windows x64 Release 主程序和 NSIS 安装包，沿用现有 `0.7.0` 版本。

## 需求

- 使用仓库既有普通入口 `npm run build` 和 `src-tauri/target` 缓存，版本、依赖、安装器和 updater 配置保持现有值。
- 按 `.trellis/spec/release/tauri-nsis.md` 和 `.trellis/spec/testing/verification.md` 先执行全量 `npm run check`，通过后再在不含 `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 的环境中执行 `npm run build`。
- 本地打包产物直接使用 `src-tauri/target/release/CodexRelay.exe` 与 `src-tauri/target/release/bundle/nsis/` 下的原始 NSIS 安装包，不额外向 `artifacts/` 复制安装包副本。
- 不访问真实 `%USERPROFILE%\.codex` 与 `%LOCALAPPDATA%\CodexRelay`，不执行安装器、不启动应用、不公开 Release/Tag 或生成 `.sig`/`latest.json`。
- 枚举并记录实际主程序和 NSIS 安装包的绝对路径、大小、最后写入时间、SHA-256、PE 版本及 Authenticode 状态，分别报告构建、安装与签名证据。
- 完成后归档本任务、记录会话日志并普通推送 `origin/main` 核验一致。

## 验收标准

- [x] AC1：全量门禁通过，路径保护有效（首次失败与根因如实保留）。
- [x] AC2：普通构建 `npm run build` 退出 0，不依赖更新私钥，未生成 `.sig` / `latest.json`。
- [x] AC3：实际主程序与 NSIS 安装包路径、大小、时间、SHA-256、PE 版本与 Authenticode 状态已逐项枚举核对，未向 `artifacts/` 复制安装包副本。
- [x] AC4：任务归档、会话日志提交及远端 `origin/main` SHA 核验完成，未混入无关任务文件。

## 打包与验证记录

### 1. 全量门禁证据
- **首次运行**（`2026-12-13T18:25:13+08:00` 执行 `npm run check`）：
  - `npm run test:trellis`：8 passed, 0 failed（通过）。
  - `npm run check:frontend`：`vue-tsc`（主应用与 release-console）均退出 0；主应用 Vitest 70 files / 427 passed；release-console Vitest 17 files / 107 passed（全部通过）。
  - `npm run check:rust`：`check:rust:deps` 通过，但 `cargo fmt --all --check` 检测到 `codex-relay-core` 3 处换行格式差异导致退出 1（根因：此前单 crate 校验未传 `--all`）。
- **修复与复跑**：
  - 执行 `cargo fmt --all --manifest-path src-tauri/Cargo.toml`，提交 `cec79bb`（`style(rust): 格式化 codex-relay-core 以通过全量格式检查`）。
  - 复跑 `npm run check:rust` 退出 0：`check:rust:deps` 通过、`cargo fmt --all --check` 通过、`cargo clippy --workspace --all-targets --all-features -- -D warnings` 通过、`cargo test --workspace` 共 551 passed, 0 failed, 4 ignored（其中 `path_safety` 3 passed，确认未触及真实 `.codex` / `CodexRelay`；4 项 ignored 为仓库既有 opt-in 慢速/原生探针）。前端与 Trellis 输入未变，沿用同轮已通过结果。

### 2. 普通构建证据（无更新私钥）
- 命令：`env -u TAURI_SIGNING_PRIVATE_KEY -u TAURI_SIGNING_PRIVATE_KEY_PASSWORD npm run build`
- 时间：`2026-12-13T18:32:20+08:00` → `2026-12-13T18:35:15+08:00`，退出码 `0`
- 源码基线：`cec79bb8b9f385b9c65764ab380600e76fb35399`

### 3. 实际产物清单（未向 `artifacts/` 复制副本）
- **Release 主程序**：
  - 路径：`D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe`
  - 大小：`21779456` 字节
  - 最后写入时间：`2026-12-13T18:35:15+08:00`
  - SHA-256：`53A80B4CFF7E251E39768A47886433AE4A2011C99F4C051DD956DA8A46A4B135`
  - PE 版本：`0.7.0` / `0.7.0`
  - Authenticode：`NotSigned`
- **NSIS 安装包**：
  - 路径：`D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe`
  - 大小：`5175854` 字节
  - 最后写入时间：`2026-12-13T18:35:15+08:00`
  - SHA-256：`B883D9C18EE759B35D9117DA6249CE7CA050F0BAFF3BD5863B3D0DD44048CA02`
  - PE 版本：`0.7.0` / `0.7.0`
  - Authenticode：`NotSigned`
- `src-tauri/target/release/bundle/nsis/` 中未生成本次 `.sig` 或 `latest.json`。

### 4. 未执行与独立边界说明
- 本轮仅完成本地普通构建与产物校验；未执行安装器、升级、卸载、开机自启、托盘/窗口人工交互、Windows Sandbox 验证、Authenticode 代码签名或 GitHub Release 发布（以上均保持未验证状态）。
