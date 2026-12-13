# CLI Profiles 支持排序并打包

## 目标

让「CLI Profiles」页面像「全局配置」一样支持手动调整顺序并持久化保存，随后完成全量门禁验证与本地 Windows Release/NSIS 打包。

## 需求

1. **CLI Profiles 排序范围**
   - 支持**组内 Profile 排序**：同一分组内有 2 个及以上有效 CLI Profile 时，支持拖动左侧排序手柄或聚焦手柄后按 `↑/↓` 调整顺序。
   - 支持**分组顺序排序**：页面有 2 个及以上分组时，支持拖动分组标题左侧排序手柄或聚焦手柄后按 `↑/↓` 调整分组显示顺序（涵盖已关联连接档案分组、`连接档案不可用` 与 `未关联连接档案`）。
   - 排序结果经 `TransactionService` 持久化到 `provider-preferences.json`（v7 可选字段 `cliProfileOrder`、`cliProfileGroupOrder`），重启/刷新后保持生效。
   - 不影响任何 `*.config.toml`、全局 `config.toml`、`auth.json`、`providers.json` 或 Windows 环境变量；已有连接绑定、模型候选、记事本打开和一键应用模型行为保持不变。

2. **边界与交互约束**
   - 筛选关键词非空时禁用排序（避免局部子集排序歧义），并给出清晰提示；清空筛选后恢复排序。
   - 操作进行中（busy）或扫描失败（readError）时禁用排序。
   - 排序提交前乐观更新列表顺序，若后端返回错误（如外部修改冲突）自动回滚到之前顺序并展示安全错误提示。
   - 名称异常/重复大小写（`command == null`）的 Profile 不可排序，但不得阻塞同页其余正常 Profile 的排序与展示。
   - 删除 CLI Profile 时同步清理 `cliProfileOrder` 中的对应项；删除连接档案或 Provider 时同步清理 `cliProfileGroupOrder` 中的对应 `connection:<id>` 项。
   - 严禁单独将内存补全的旧 Provider 投影写回 `provider-preferences.json`。

3. **打包交付**
   - 改动完成后按 `.trellis/spec/release/tauri-nsis.md` 与 `.trellis/spec/testing/verification.md` 执行全量 `npm run check`，通过后在不含 `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 的环境中执行 `npm run build`。
   - 直接使用 `src-tauri/target/release/CodexRelay.exe` 与 `src-tauri/target/release/bundle/nsis/` 下的原始 NSIS 安装包，不向 `artifacts/` 复制副本，不生成 `.sig` / `latest.json`。
   - 枚举并记录主程序与 NSIS 安装包的路径、大小、最后写入时间、SHA-256、PE 版本和 Authenticode 状态。

## 验收标准

- [x] AC1：`provider-preferences.json` v7 兼容读写可选 `cliProfileOrder` 与 `cliProfileGroupOrder`，非法/重复项拒绝，旧文件只读兼容。
- [x] AC2：`CliProfileService::list()` 按保存顺序投影 Profiles 并返回 `groupOrder` 与 `fingerprints`；`CliProfileService::reorder()` 经 `TransactionService` 校对指纹与精确排列、写前/写后验证、创建事务备份（`reorder_cli_profiles`）且不落盘旧 Provider 投影。
- [x] AC3：删除 CLI Profile / 连接档案 / Provider 时清理对应排序残留；外部新增/删除 Profile 文件时列表平滑降级而不报错。
- [x] AC4：前端 `CliProfileList` / `useCliProfiles` / `CliProfilesView` 支持拖拽手柄与 `↑/↓` 排序分组及组内 Profile，含无障碍提示、busy/筛选禁用、失败回滚与预览 mock 同步。
- [x] AC5：规范文档更新、全量 `npm run check` 通过、`npm run build` 生成 Release 主程序与 NSIS 安装包并核对全部产物元数据。
- [x] AC6：完成提交、任务归档、会话日志记录及普通推送 `origin/main` 核验一致。

## 验证与打包证据

### 1. 全量门禁证据（工具链 `rustc 1.97.1` / `clippy 0.1.97`）
- **首次运行 `npm run check`**：
  - `npm run test:trellis`：8 passed, 0 failed（通过）。
  - `npm run check:frontend`：`vue-tsc`（主应用与 release-console）均退出 0；主应用 Vitest 70 files / 433 passed；release-console Vitest 17 files / 107 passed（全部通过）。
  - `npm run check:rust`：`check:rust:deps` 与 `cargo fmt --all --check` 通过；`cargo clippy --workspace --all-targets --all-features -- -D warnings` 在新增单元测试 `provider_preference_service.rs:1285` 报告 1 处 `clippy::field_reassign_with_default` 导致退出 101。
- **修复与复跑**：
  - 将该测试初始化改为结构体字面量 + `..Default::default()`，复跑 `npm run check:rust` 退出 0：`check:rust:deps` 通过、`cargo fmt --all --check` 通过、`cargo clippy --workspace --all-targets --all-features -- -D warnings` 0 警告通过、`cargo test --workspace` 共 560 passed, 0 failed, 4 ignored（其中 `path_safety` 3 passed，确认未触及真实 `.codex` / `CodexRelay`；4 项 ignored 为仓库既有 opt-in 慢速/原生探针）。前端与 Trellis 输入未变，沿用同轮已通过结果（并单独复核 `npm run test:release-console`：17 files / 107 passed）。

### 2. 普通构建证据（无更新私钥）
- 命令：`env -u TAURI_SIGNING_PRIVATE_KEY -u TAURI_SIGNING_PRIVATE_KEY_PASSWORD npm run build`
- 时间：`2026-12-13T22:07:52+08:00` → `2026-12-13T22:11:20+08:00`，退出码 `0`
- 源码基线：`025979fb1bb139617be99c07c491caae41e7b042`

### 3. 实际产物清单（未向 `artifacts/` 复制副本）
- **Release 主程序**：
  - 路径：`D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe`
  - 大小：`21930496` 字节
  - 最后写入时间：`2026-12-13T22:11:20+08:00`
  - SHA-256：`E34886FFDFB77BB04E0204408EF8D3A729EB204F6097433D318619CE5CC9B7B0`
  - PE 版本：`0.7.0` / `0.7.0`
  - Authenticode：`NotSigned`
- **NSIS 安装包**：
  - 路径：`D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe`
  - 大小：`5211197` 字节
  - 最后写入时间：`2026-12-13T22:11:20+08:00`
  - SHA-256：`F657D9CACD4851FA86DE27BC697DAC7B96370F2F3111D46CBB42D5789CBF19DC`
  - PE 版本：`0.7.0` / `0.7.0`
  - Authenticode：`NotSigned`
- `src-tauri/target/release/bundle/nsis/` 中未生成 `.sig` 或 `latest.json`。

### 4. 未执行与独立边界说明
- 本轮完成代码改动、全量门禁验证与本地普通构建；未执行安装器、升级、卸载、开机自启、桌面端原生拖放实机观察、Windows Sandbox 验证、Authenticode 代码签名或 GitHub Release 发布（以上均保持未验证状态）。

