# 实施与验证

## 当前阶段
阶段 3：检查与规范更新完成，进行工作提交、归档、日志和最终推送。

## 顺序
1. [x] 创建任务、加载规范，记录需求；前端只读辅助探索。
2. [x] 运行 connection_workflow 基线：3/3 通过，Cargo 30.16 秒、测试 0.29 秒。
3. [x] 隔离复现悬挂根因，记录失败测试或桌面观察。
4. [x] 最小修复并补成功/外部漂移的相邻回归。
5. [x] Trellis check：受影响完整模块、直接消费者、路径与静态检查。
6. [ ] 更新必要规范、精确提交、归档、会话记录、普通推送及远端 SHA 核对。

## 检查范围
先按共享连接服务、事务、IPC 的实际修改决定最低充分范围。候选为 connection_workflow、connection_service_tests、coordinated_tests、Provider workflow、path_safety 及受影响 package Clippy/fmt。前端未修改时复用静态追踪，不运行无关全量或发布。

## 安全
全部文件夹具使用 tempfile / AppPaths::for_test。真实目录、用户密钥与安装实例不参与调试。保持 main，初始工作区干净，无需新分支。

## 根因与验证记录
- 红色测试：`cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --test connection_workflow creating_connection_reports_conflict_when_bound_provider_was_removed` 退出 1；在 `connection_state.rs:224` 出现 `index not found` panic。
- 最小修复后同一命令退出 0，1/1 通过；未修改事务与前端生产代码。
- 本机 Tauri 2.11.5 `ipc/mod.rs:371` 的 async responder 先 await command 才 return_result；panic 没有正常 response，符合前端 Promise pending 与持续 busy 机制。未读取用户真实配置，不能证明其安装实例的具体漂移内容。
- 扩充后的测试覆盖 7 种全局配置漂移和恢复后重试。首轮因 Summary 未实现 PartialEq 出现编译错误；改为比较公开 JSON 投影，不修改生产 DTO。最终 connection_workflow 4/4 通过，测试 0.26 秒。
- `npx vitest run src/composables/useConnections.test.ts src/services/connection.test.ts` 退出 0，2 文件、5/5 通过；验证冲突 IPC、busy 清理及重试。
- 新增配置漂移契约与测试要求到 `project/connection-model-groups.md`；产品能力未变化，无需修改 About。
- Context7 Tauri 请求 2.11.5，服务返回最近 2.11.6 文档；根因判断使用本地实际 2.11.5 源码与执行测试。未升级依赖。

## 已知范围
本轮不构建、不安装、不发布新版本，不操作当前安装实例。另发现排队刷新可能覆盖失败消息的前端独立问题；它不能解释持续 busy，本轮不混入修复。

## 最终必要检查
- Rust 1.97.1 测试：connection_workflow 4、connection_service_tests 11、coordinated_tests 3、group_launch_tests 2、provider_workflow 6、path_safety 3；共 29 项通过，退出 0。
- 前端：连接 composable/IPC 5 项；ConnectionBindingPanel、CliProfilesView、ProvidersView 38 项；共 43 项通过，退出 0。
- `npm run typecheck` 退出 0。
- `cargo +1.100.0 fmt --manifest-path src-tauri/Cargo.toml -p codex-relay-core --check` 退出 0。
- `cargo +1.100.0 clippy --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --all-targets --all-features -- -D warnings` 退出 0，59.53 秒；与 CI 相同工具链。
- `git diff --check` 通过；受跟踪敏感数据文件 0，变更及任务文件高置信度密钥前缀命中 0；所有 fixture 均为明确假 Key。
- 初始及最终代码审查确认唯一生产变更是 TOML 安全读取，已通过测试的输入未继续修改，证据可用于提交/归档。
- 默认分支远端 HEAD 为 main；本地只有 main 且仅一个工作区，跟踪 origin/main，无需额外分支合并或清理。

## 提交计划
工作提交：`fix(connections): 避免旧关联配置缺失导致创建请求挂起`；精确包含 connection_state、connection_workflow、两个前端回归文件、共享档案规范和本任务材料。
随后由 Trellis 生成归档与会话日志提交，统一普通推送至已配置 origin/main。未发现无关改动。
