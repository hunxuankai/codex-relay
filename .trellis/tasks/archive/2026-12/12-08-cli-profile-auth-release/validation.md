# v0.7.0 本地验证记录

候选版本 v0.7.0。全量门禁使用临时成对 Relay 覆盖；签名私钥和密码从执行环境移除。没有访问真实 Codex/Relay 用户数据。

## 已通过门禁

| 阶段 | 退出码 | 耗时（秒） | 日志 SHA-256 |
| --- | ---: | ---: | --- |
| trellis | 0 | 1.62 | `b0a567c392056fe22fbf9917863fc1820f1ff89148c7497b2a23b601943c688a` |
| typecheck | 0 | 13.38 | `4c5c08572e67848b2a54f03062cd5285cc6bd526290bedeaaa845d12267754c8` |
| frontend | 0 | 266.57 | `71396952346e0e6a347aff01c07f94cb329ef6e7cb783744c73bddb041ddad82` |
| console-typecheck | 0 | 23.81 | `637e1c974ee9ba224f2af10284c34052e19e7631b05e51711e6e35ddadd692b8` |
| console-frontend | 0 | 82.57 | `48fab14601fc7e2f20a251a65e402683f4f11b78c92c46265d4c0026d5bdaf5e` |
| rust-deps | 0 | 3.95 | `c323d7b68f73a57cceceb113e24f7baaab0fd4a681c77e8c3da377e1fd6a09cf` |
| rust-fmt | 0 | 1.76 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| rust-clippy | 0 | 48.46 | `a2fc935c245122afd9ee4be345f3b6d6e028dc08060d35955a41a6811ff03f4c` |
| rust-tests | 0 | 319.94 | `95f22c4503cdc65e73dca8706a6a15c75abf7d319473e93481310578dfa9941d` |

主 Vitest 63 文件/348 项，发布控制台 17 文件/107 项；Rust workspace 24 组结果共 509 通过、0 失败、3 忽略。忽略项未计为通过。
Trellis、两套类型、依赖图、fmt、workspace 严格 Clippy 均退出 0。普通构建的结果与实际产物将在命令结束后追加。

原始日志保留在本机忽略目录 `artifacts/cli-auth-release/`。
本次未执行安装、UAC、应用内升级、重启、卸载或 Windows Authenticode。

## 普通构建

移除本进程签名变量后 `npm run build` 退出 0，耗时 373.22 秒；保留 JS chunk 超过 500 kB 提示，没有屏蔽门禁。此为普通构建，不等同于 updater 签名、安装或升级证据。

| 实际路径 | 字节 | 最后写入 UTC | SHA-256 |
| --- | ---: | --- | --- |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe` | 21033984 | `2026-12-08T12:14:56.195900+00:00` | `7699003b1f9b0705222e2541feae1715eeebc07f84d77bb1801a4c09923d5b27` |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe` | 5030715 | `2026-12-08T12:14:56.134355+00:00` | `706f557c0b12d7bd8fc338eca8aa8982b16afab98ec3453f28d107bc7a029593` |

普通构建日志 SHA-256：`c7a2bb278c7dc5d45e033240e7bbf6b53765ba3b2343e6caa04999dd953775bf`。

## 首轮远端失败与同工具链修复

- 首轮候选 e917afc、Run 48058265184：完整检查于 2026-12-08T12:22:20Z 失败，Draft 构建 skipped；线上未变更。
- CI Rust/Clippy 1.100.0 新增固定长度分块 lint，本机初轮默认 1.97.1 未报。修复 user_environment 的字节分块为 as_chunks::<2>()，补工具链核对规范。
- 同工具链本地 Clippy 又指出模型组测试索引循环，改等价迭代器；最终 1.100 workspace Clippy 退出 0，workspace 全测试退出 0，未降低门禁或超时。
- 前端、Trellis、类型和依赖输入未变，前一完整检查证据按失效范围复用；新 Rust 全量与普通构建覆盖修改后的候选。

## 修正候选最终构建（Rust 1.100.0）

workspace fmt/Clippy/tests 与移除 updater 签名变量的普通构建均退出 0。Rust 测试 509 通过/0 失败/3 忽略；最终构建约 286 秒。前端无输入变化，复用上文全量证据。

| 最终产物实际路径 | 字节 | 最后写入 UTC | SHA-256 |
| --- | ---: | --- | --- |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe` | 20995584 | `2026-12-08T12:48:45.895627+00:00` | `5cb5ee67475ea98dcf59a2fdb3e6c431240046f27b0118c7b791630b45265d16` |
| `D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe` | 5039152 | `2026-12-08T12:48:45.038879+00:00` | `ced04da0d8557ea1026de848eb793937f5dddabd912155e3390b681f15183450` |

| 最终阶段日志 | SHA-256 |
| --- | --- |
| `rust100-deps` | `c323d7b68f73a57cceceb113e24f7baaab0fd4a681c77e8c3da377e1fd6a09cf` |
| `rust100-fmt` | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `rust100-clippy` | `9e8d616cc56e03b40690e88aba3cc449f8ed82c8a8062b7b424dda96ebb36f24` |
| `rust100-tests` | `d92319c63718bde6e1d804aae21154d42dc323f944ba490bcf4872563ac82d85` |
| `rust100-build` | `be370208032cf734bdbdf73011ecc3513c2e9a8f53f922a058d9952651dc1069` |
