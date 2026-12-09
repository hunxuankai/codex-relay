# 实施与验证

## 当前阶段
阶段 3：受影响范围检查、规范同步及最终审查完成，执行工作提交、归档、日志与普通推送。

## 顺序
- [x] 加载 Trellis、系统化调试及相关安全/前后端/测试规范，确认 main 工作区初始干净。
- [x] 记录问题、验收、设计和边界。
- [x] 激活任务；后端全局和 CLI 独立创建/真实冲突红色回归及最小修复。
- [x] 前端创建失败保留输入/重试、busy 防重、排队刷新保留错误均先红后绿；补清理回归。
- [x] 覆盖连接服务、直接消费者、协调事务、路径与静态检查。
- [ ] 更新规范与验证记录，精确提交、归档、日志、推送并验证远端 SHA。

## 验证范围
改动触及连接同步与秘密表单生命周期，执行 connection_workflow、connection_service_tests、coordinated_tests、group_launch_tests、provider_workflow、path_safety；前端连接表单/视图/composable/IPC 及直接绑定消费者回归、vue-tsc；Rust core fmt/Clippy；diff 与秘密审计。无需无关发布/安装器全量。

## 安全与交付
全部文件测试使用 tempfile/AppPaths::for_test；假 Key 使用 test-key-*-not-real；保持当前 main，不创建开发分支。源代码交付，不宣称已更新用户安装实例。

## TDD 行为切片与公开边界（启动前）
1. ConnectionService.create：旧全局路由漂移时创建无关档案成功且原 config/auth 字节不变；使用真实临时文件和公开服务，无 mock。
2. ConnectionService.save_urls/save_keys：被修改值对应的旧引用漂移仍失败；CLI 文件/用户变量漂移同样覆盖。文件真实，UserEnvironment 使用现有 TestEnvironment，禁止原生用户注册表。
3. ConnectionService.create：读取后真实四文件发生变化仍拒绝；更新基线后重试。
4. ConnectionsView + 真实 ConnectionCreateForm/useConnections：通过填写密码输入、提交、服务拒绝、刷新及重试验证草稿保留/成功清空；仅 mock typed Tauri service，关闭其它无关管理对话框。
5. ConnectionCreateForm：busy 阻止重复 submit；取消/收起/卸载清理生命周期。useConnections 排队刷新错误提示如受影响则补独立行为回归。

只读辅助 Agent 因服务 429 超出重试限制结束，未产生结论或改动；主会话直接完成相关追踪。

## 已取得的验证证据
- 全局独立创建专项：先退出 1，EXTERNAL_MODIFICATION_CONFLICT；最小修复后退出 0，1/1 通过。
- CLI 独立创建专项：先退出 1，同一冲突错误；修复同步范围及写后验证范围后退出 0，1/1 通过（Token/EnvKey 文件修改、删除、用户变量漂移共 5 种场景；每种同时验证真实共享 Key 修改仍冲突且无写入）。

- 前端真实表单回归先退出 1（失败后输入值为空），移除提交前清空后退出 0；busy 回归先退出 1（仍 emit），补 submit 守卫后退出 0。
- 排队刷新回归先退出 1（错误被置 null），区分手动/后台刷新后退出 0，4/4 composable 通过。
- 完整相关前端 8 文件 50 项通过，含创建完整流程、成功/取消/收起/离开清理、绑定及直接消费者；vue-tsc 退出 0。
- connection_service_tests 12/12 通过，含相同漂移场景下仍能为新档案绑定另一个 CLI 目标。
- git ls-remote --symref origin HEAD 确认默认分支为 main；仅一个本地 main 分支及一个工作区，已配置 origin/main。

## 缺陷复盘
1. 根因类别：B（共享写入边界过宽）、D（缺少完整失败重试 UI 流程）、E（把新增独立数据等同于同步所有历史绑定）。
2. 前次修复：将 TOML 缺失路径的 panic 转为冲突，解决悬挂，但旧测试仍把无关创建被阻止作为正确行为，刷新无法解决旧引用的语义漂移。
3. 预防：实际变更集合驱动运行目标同步/验证，保留真正触及目标的冲突矩阵；表单保存失败链路用真实组件覆盖。两种防护均已实施。
4. 系统性范围：检查 global、CLI、model groups 直接消费者、备份和回滚；不自动解除旧引用，也不扩展到无关发布/安装器。
5. 知识沉淀：更新连接模型组既有七章契约和前端局部草稿/事件刷新规范；本项目没有 src/templates/markdown/spec 生成模板，不创建副本。

- 最终审查发现显式重存同值全局绑定可能被跳过：新增公开 bind_global 回归先失败（意外成功），内部 commit/persist 增加单个 global_target 后 connection_service_tests 12/12 再次通过。不是回避冲突，而是仅排除无关目标。
- About 页面仍准确描述共享实际值同步与秘密边界，无需修改。普通 DTO/Schema、TransactionService、备份与回滚实现均未改动。
- 已通过协调事务回滚 3/3、模型组应用 2/2；独立路径安全 3/3、Provider workflow 6/6、连接 workflow 5/5；显式目标补充后重跑直接受影响 Rust 测试与静态检查。
- 高置信度秘密扫描覆盖 17 个本任务改动/新增文件，命中 0；已跟踪 auth.json/providers.json/.env 数据文件 0。只使用临时假 Key，未读取真实用户实例配置。

## 最终验证（所有命令退出 0）
- `npx vitest run src/components/connections src/composables/useConnections.test.ts src/services/connection.test.ts src/views/ConnectionsView.test.ts src/views/CliProfilesView.test.ts src/views/ProvidersView.test.ts`：8 文件、50 项通过；此后前端代码及测试未变，复用本轮证据。
- `npm run typecheck`：vue-tsc 通过；对应输入未变。
- `npm run test:rust:lib -- connection_service_tests`：12 项通过，含最后补充的显式原全局绑定冲突。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --test connection_workflow --test provider_workflow --test path_safety`：5 + 6 + 3 项通过，最后实现修改后已重跑。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --lib coordinated_tests`：3 项通过，协调器/故障注入代码未变，复用本轮证据。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --lib group_launch_tests`：2 项通过，最后签名变化后已重跑。
- Rust 测试工具链 1.97.1；`cargo +1.100.0 fmt --manifest-path src-tauri/Cargo.toml -p codex-relay-core --check` 通过；`cargo +1.100.0 clippy --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --all-targets --all-features -- -D warnings` 通过（6.91 秒）。
- 总计 81 项相关测试通过。未触发全量/发布门禁；不声称已构建、安装或替换用户运行实例。
- 检查覆盖全部生产差异：ConnectionCreateForm、useConnections、connection_state、connection_service 的目标参数传播、group_launch_service 直接调用；公开 IPC DTO 与存储版本未变化。

## 提交计划
工作提交：`fix(connections): 修复新建档案被旧引用阻塞与失败丢失密钥`，包含本任务全部代码、回归、规范和材料；随后归档、日志提交，统一普通推送 origin/main。无无关改动。
