# 验证记录：支持 GPT-6.3 Astra

## 相关检查

| 命令 | 结果 |
|---|---|
| `npm run test:rust:lib -- provider_preference_service` | 23 项通过 |
| `npm run test:rust:provider-workflow` | 7 项通过；覆盖新模型五档强度、Fast 投影及非法输入保持受管文件不变 |
| `npm run test:rust:path-safety` | 3 项通过 |
| `npx vitest run src/components/ProviderEditor.test.ts src/components/ProviderPreferenceControls.test.ts src/views/ProvidersView.test.ts` | 3 个文件、31 项通过 |
| `npm run typecheck` | 通过 |
| `cargo fmt --all --check --manifest-path src-tauri/Cargo.toml` | 通过 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml -p codex-relay-core --all-targets --all-features -- -D warnings` | 通过 |
| `git diff --check` | 通过 |

## Release 打包

- `npm run build` 退出码为 0，生成 Release 主程序和 Windows x64 NSIS 安装器。
- 主程序二进制包含 `gpt-6.3-astra`。
- 构建时在当前进程中移除 `TAURI_SIGNING_PRIVATE_KEY` 与 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`；本次为普通未签名构建，没有生成发布 updater 签名资产。
- Vite 报告 `@vueuse/core` 注释位置提示及大于 500 KB 的分块警告；构建继续成功。

| 产物 | 字节数 | 最后写入时间 | SHA-256 | Authenticode |
|---|---:|---|---|---|
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe` | 21358080 | 2026-12-12 14:34:59 +08:00 | `D101AAE6ACA574166DAA991ED1064207DCBB2944A48005743B25E14D93CA9F3C` | `NotSigned` |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe` | 5081052 | 2026-12-12 14:34:59 +08:00 | `EB818F6DA4EE0A7ED489C97DBC8E63636A9F5BB3E5CA49798EF39C913D9BB8A1` | `NotSigned` |

本次只验证产物生成、文件元数据、SHA-256、Authenticode 状态和模型 ID 字符串存在性；未运行安装器、未安装、未验证升级/卸载，也未发布。
