# 打包 UI/UX 重构版 Windows 安装包

## 目标

用户要求对当前包含 UI、UX 与视觉重构改动（提交 `8f8cf72`）的 `main` 基线（`ea5ccb5`）按现有 `0.7.0` 版本打包本地 Windows Release 主程序与 NSIS 安装包。

## 需求

- 使用仓库既有普通构建入口（`npm run check` → `npm run build`），复用 `src-tauri/target`，不修改版本号、依赖或安装器配置。
- 仅构建和核对产物，不安装、不启动应用、不发布 GitHub Release 或 Tag，不生成 updater 签名资产。
- 不访问真实 Codex / Relay 用户配置；所有自动化测试继续使用隔离临时路径。
- 按 `.trellis/spec/release/tauri-nsis.md` 与 `.trellis/spec/testing/verification.md` 运行全量门禁，保留命令日志、真实失败与警告。

## 验收标准

- `npm run check` 与 `npm run build` 均退出 `0`。
- 枚举实际生成的 Release 主程序与 NSIS 安装包绝对路径、字节大小、最后写入时间、PE 版本、SHA-256 和 `Get-AuthenticodeSignature` 状态。
- 向用户提供安装包路径与校验信息；明确区分构建生成与签名、安装/升级验证。
- 完成任务验证记录、提交、归档、会话日志及 `origin/main` 普通非强制推送并核对 SHA。

## 说明

本任务为基于既有构建入口的轻量打包操作，PRD 与验证记录即可满足要求；用户已明确要求“打包”。
