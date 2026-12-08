# CLI Profiles 双认证方式实施计划

## 当前检查点

- 阶段：Phase 3 提交收尾；2026-12-08 用户明确要求“开始实施”，当前实现及必要质量门禁完成。
- 已完成：现有解析/编辑、绑定渲染、模型命令、协调事务和恢复路径研究；上游认证优先级核对；PRD 收敛与设计草案。
- 已加载 `trellis-before-dev`、相关层规范与 Vue 约定；工作区除本任务规划材料外干净，在主分支 inline 实施。
- 已通过切片：Token/env/双字段列表识别（`npm run test:rust:lib -- cli_profile`，15 项）；v5 只读升级到 v6（`-- provider_preference_service`，21 项）。两者先有目标行为失败记录。
- 已通过：Token 保存、继承隔离与双向转换 CLI 专项 17 项；混合绑定与恢复 connection 专项 12 项；新组默认 Token/旧组复用与部分写失败回滚 group 专项 2 项；列表/弹窗/关联/分组前端 11 项；前端类型检查；Token 字段日志脱敏 3 项。均保留本会话实际命令及先失败后通过证据。
- 已完成边界：旧变量占用后切回 env 另建变量、同名 Provider 路由避让、组复用后改 Key、字段类型/空 Token、Token 冲突/故障回滚及显式 UI 切换。进入最终质量门禁与提交。
- 同一功能需端到端一致交付，不拆成可单独上线的不完整“只识别”任务。主会话 inline 实施和检查，以下切片按依赖顺序推进。

## 行为切片与 TDD 顺序

每片先运行一个因目标行为缺失而失败的公开行为测试，再实现最小改动，专项绿色后重构。不得把本计划或静态研究写作测试通过证据。

| 顺序 | 公开边界与操作 | 预期结果 / 断言 | mock 边界 |
| --- | --- | --- | --- |
| 1 | 隔离 Codex 契约与 `CliProfileService::list`：Token、env、双字段、缺失/空/错类型、默认继承 | 按支持版本解释有效模式；双字段 env 优先且缺值不回退；无写入/泄密；建立同进程环境两次启动读取新 Token 的证据 | 本地 HTTP Mock 与安全进程设施；实际配置层合并不 mock；不得访问真实 Home |
| 2 | 偏好服务读取 v1—v5 并进行显式事务保存 | 旧 CLI 绑定保持 env，只读不落盘；新保存 v6 显式模式，未知模式拒绝；历史模型偏好不丢 | 真实临时 JSON、解析和事务，不 mock 持久化 |
| 3 | 外部 `prepare/save/apply`：普通更换、切换、沿用当前或命名 Key | 正确目标和方式，Token-only 不调用用户环境；租约过期/复用和来源漂移无写入；前端只传源 ID/手输新值 | 隔离用户环境 backend、故障注入 FileOps；真实 TOML 与共享锁 |
| 4 | 外部继承/共享 Profile 的改 Key 和两向切换 | 只当前入口独立，父层相反字段不能残留生效；全局/其他 Profile/共享变量不变，未知 Provider 不覆盖 | 真实临时双层 TOML与变量模型；实际合并、局部渲染与写后验证不 mock |
| 5 | `ConnectionService::bind_cli` 和共享 Key 保存：env/Token 混合绑定 | 独立选择、各按所选方式同步；Token 不依赖遗留变量；已关联仍不能绕开档案独立写 Key | 隔离环境和受控写故障；真实连接引用、密钥存储和事务 |
| 6 | `GroupLaunchService::prepare/apply/saved/command`：新组、env 选择、复用、过期 plan | 新组默认 Token、旧组保留方式、预览不写、配置漂移禁用复制，完整 Token 绑定正常复制 | 模型发现网络可 mock；实际 plan/文件/凭据/绑定完整性不 mock |
| 7 | 备份恢复与协调事务：env↔Token、混合绑定、关联前快照、写入/验证/恢复故障 | 精确字节和存在状态恢复；必要快照缺失及外部漂移拒绝；不完整恢复保留 marker，Token 不误管理遗留变量 | FileOps/KTM 注入故障，真实快照、原子替换边界与回读 |
| 8 | typed IPC、卡片/外部弹窗/关联表单/模型组 UI | 模式标签与状态正确、仅显式保存切换、取消与晚响应不写；焦点、窄窗、明暗主题及草稿清空；README/About 一致 | Vue 测试只 mock typed Tauri service/composable，不 mock 同一组件待验证的公开行为 |

## 受影响位置

- Core 模型与读取：`models/cli_profile.rs`、`models/connection.rs`、`models/model_groups.rs`、`services/cli_profile_catalog.rs`、`services/provider_preference_service.rs`。
- Core 业务：`cli_profile_service.rs`、`connection_state.rs`、`connection_service.rs`、`group_launch_service.rs`、`connection_restore.rs`、`transaction_service/coordinated.rs` 及直接测试。优先提取一个可复用认证解析/渲染模块，避免多个服务各维护判断。
- IPC：`src-tauri/src/commands/cli_profile_commands.rs`、连接/分组 command 及注册位置；`src/services/tauri.ts`、相关 DTO 与 service 测试。
- UI：`CliProfileList.vue`、`ProfileKeyDialog.vue`、`CliProfilesView.vue`、`useCliProfiles.ts`、`connections/ConnectionBindingPanel.vue`、模型组组件、`useModelGroups.ts` 及直接消费者测试。
- 文档/规范：README、About 说明及测试；security/profile-environment-credentials、transaction-safety、data-retention，project/connection-model-groups、product-contract 及 backend/service-boundaries 中格式/能力说明。

## 最低充分验证

影响是共享 DTO、配置、秘密、事务和偏好兼容：覆盖相关 Core 模块、路径安全、Provider/连接流程与直接前端消费者，不因提交/归档顺带运行发布控制台或安装器。

以下为计划入口，尚未执行。实际新增组件测试并入对应模块命令；相关输入不变的成功证据可以复用。

```powershell
npm run check:rust-dev-env
npm run test:rust:lib -- cli_profile
npm run test:rust:lib -- connection_
npm run test:rust:lib -- group_launch
npm run test:rust:lib -- provider_preference_service
npm run test:rust:lib -- transaction_service
npm run test:rust:path-safety
npm run test:rust:provider-workflow
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --test connection_workflow
npm test -- --run src/services/tauri.test.ts src/views/CliProfilesView.test.ts src/composables/useConnections.test.ts src/composables/useModelGroups.test.ts src/components/connections/ModelDiscoveryPanel.test.ts src/views/AboutView.test.ts
npm run typecheck
cargo fmt --all --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -p codex-relay-core -p codex-relay --all-targets --all-features -- -D warnings
git diff --check
```

另做独立临时 CLI 契约验证，记录实际可执行版本、隔离环境、Mock 命中和进程/临时目录清理结果。无法安全隔离或缺少所需 CLI 能力时停止该实验并如实报告限制，不用真实凭据替代。

## 风险与回滚点

- v6 为兼容边界：先补 v5 只读迁移与混合恢复测试；旧格式备份原字节保留，不通过降级程序重写 Token 绑定。
- Profile 和变量的模式差异属于同一事务语义：以每片失败注入防止“配置保存了但绑定/恢复仍按旧方式工作”。
- 继承字段无法靠删本地字段消除：先验证有效合并，再决定是否派生局部 Provider；生成前检查冲突，保留原 Provider。
- Token 进入配置与快照后，新增脱敏泄漏面需要覆盖 DTO、错误、Debug、日志、备份元数据、UI 和命令行。普通页面不预填旧 Token。
- 切换只停用旧环境引用，不自动删除变量；切回/恢复写入时仍执行所有权、共享与系统同名检查。
- 每个阶段更新本检查点；实施完成通过 Trellis check 后精确暂存、中文提交、按已配置上游普通 push 并核对远端 HEAD。若使用非主分支，验证合并主分支后清理已完整合并且无进行中工作分支。

## 规划审查

- [x] 三项产品选择已进入 PRD，需求和验收使用稳定 ID。
- [x] 可观察切片、公开边界、mock 边界与安全验证明确。
- [x] 设计覆盖识别、对应编辑、切换、新建、关联、命令和恢复，未创建第二套生命周期。
- [x] 用户审查最终方案并明确授权实施（2026-12-08：“开始实施”）。
- [x] 实施前刷新本任务上下文和受影响规范，运行 `task.py start`。

## 最终验证记录（2026-12-08）

### 范围与门禁

本次涉及 CLI 凭据、共享 DTO、偏好格式、事务和日志脱敏。按 verification.md 验证 Core 完整模块、直接桌面 command、相关 Vue/IPC、Provider/连接/路径集成，以及共享脱敏的发布日志直接消费者；未触发安装器/发布候选全仓门禁。

| 命令/范围 | 已观测结果 |
| --- | --- |
| `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --lib -- --quiet` | 267 通过、0 失败、2 个显式 ignored；含最新 v6 严格模式和双认证行为。 |
| Core `path_safety`、`provider_workflow`、`connection_workflow` 三个集成入口 | 3 + 6 + 3 = 12 项通过；新增 Token 保存路径审计，默认哨兵不变。 |
| 主应用 `commands::tests` | 最终复核 12 项通过；含 CLI 列表/环境隔离与安全结果。 |
| 前端直接消费者（typed service、CLI View、connections、model groups、About） | 相关文件通过；CLI View 最新独立复核 11 项通过，About 修正后独立 3 项通过。初始命令的路径子串匹配额外运行发布控制台同名 tauri 测试 6 项，亦通过。 |
| `npm run typecheck` | 退出 0。 |
| 明确指定 CLI EXE 的 `real_cli_profile_reads_updated_bearer -- --ignored --nocapture` | Codex 0.174.0：同一 env 两次启动分别从临时 Profile 读取两把假 Key，本地 Mock 验证，临时根不存在断言通过。 |
| `cargo fmt --all --check --manifest-path src-tauri/Cargo.toml` | 最终退出 0。 |
| Clippy | `-p codex-relay-core -p codex-relay --all-targets --all-features -- -D warnings` 最终退出 0。 |
| 共享日志直接消费者 | `cargo test -p codex-relay-release-console --lib infrastructure::release_log::tests -- --quiet`，9 项通过；覆盖 core 脱敏变化的直接消费者。 |

### 真实失败与处置

- 初始 Token/转换/混合同步/恢复/默认新建测试因旧功能缺失失败，按切片实现后通过。
- 偏好升级后旧断言仍期望 v5，及把 v6 当未知版本的测试失败；更新为当前 v6/未知 v7，267 项完整 Core 检查通过。
- 隔离 CLI 初次失败：实验 Profile 缺 Provider name，CLI 在配置校验拒绝，Mock 未命中；补齐实验配置后通过。未放宽安全门禁，实验失败及成功均验证临时目录清理。
- Clippy 首次指出 format! 冗余借用，修正后检查通过；最终有边界变更，收尾再复核对应包。
- 前端 CLI Token 首次复跑在并行 Rust 编译期间超过默认 5 秒；没有提高超时，结束编译后用 `--maxWorkers=1` 独立复核完整 CLI View 11 项通过（Token 用例 4758ms）。测试并发配置和生产超时未改。
- 同名 Provider/组复用改 Key 的追加回归先失败：分别补路由避让、保留旧 env 绑定的变量与文件基线，专项通过。

### 验收对照与限制

AC1—AC10 均有相关 Core、Vue 或隔离 CLI 证据。已同步长期规范、README 与 About；没有真实凭据或用户数据操作。
未进行安装/升级/签名/发布、生产联网认证或 Windows 原生 GUI 人工验收；不能以测试通过代替这些行为。

### 最终收尾

工作提交、任务归档、会话日志和普通推送依 Trellis 阶段执行；当前使用主分支 main，仓库未创建其他分支。

### 代码审查记录

- 确认列表/prepare/save/绑定/模型组/命令/恢复均消费同一 authMode；Token-only 不经环境写入。
- 用户新建默认值不套用旧绑定，旧 v5 读取无写入；v6 未知/缺失模式与 env 缺变量拒绝。
- 外部编辑使用同一共享锁及配置/目标/来源基线；prepare 后新增关联在提交前再次拒绝。
- 路由/变量命名避让既有外部内容，Provider 同名与旧变量占用专项先失败后通过。
- 共享转换逻辑集中在 profile_auth；CLI 大量测试移入独立 tests 文件，未创建重复事务或秘密存储。
- 相关输入未变的检查复用，只有失败或影响输入变化时重跑；没有触发全仓安装/发布验证。

最终内容/秘密/引用/暂存检查通过：仅精确暂存本任务 62 个文件，工作树无无法识别改动；`git diff --cached --check` 退出 0。工作提交后由 task.py 归档及 add_session.py 记账，再普通推送 main。
