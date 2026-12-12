# 实施及证据

## 阶段
- [x] 规范和根因调查，父子任务材料收敛。
- [x] R1：窗口配置断言先失败；修复后 release-config/ProviderList/useProviders 共 37 项通过。
- [x] R2：自身绑定删除先因 CONNECTION_ENTRY_IN_USE 失败，修复后 Provider 工作流 10 项通过；弹窗归属先因错误关闭失败，修复后相关 UI 58 项通过。补充独立档案保留的确认文字后重跑视图。
- [x] R3：无父控制台宿主回归在缺标记时失败，CREATE_NO_WINDOW 后自检 9 项通过；1 个 ignored 条目是被父测试显式启动并执行的夹具。
- [x] 集成检查与规范同步。
- [x] 工作提交完成：19e21e7。收尾按 Trellis 顺序归档三个子任务和父任务、记录会话日志，最后普通 push 并核对远端 SHA；实际推送结果以会话最终 Git 证据为准。

## 验证选择
可圈定的跨层修复：ProviderList/useProviders/ProvidersView/ConfirmDialog、Tauri 窗口配置、自检模块、Provider/连接工作流和 path_safety，前端类型、Rust fmt/受影响包 Clippy。窗口交互设置不改变构建链或全局测试配置，不触发无关发布控制台全量。

计划命令：相关 npx vitest run、npm run typecheck、npm run test:rust:provider-workflow、npm run test:rust:path-safety、npm run test:rust:lib -- connection_service_tests、根 crate 自检测试、受影响包 Clippy、cargo fmt --check、git diff --check。必要时运行安全双覆盖应用取 Windows 证据。

## 回滚点
三个切片顺序实施；不迁移数据，代码回退可恢复旧行为；main 上统一提交，无非主分支清理。

## Windows 探测调整记录
最初用 CONOUT$ 是否可打开判断控制台，加入无窗口标记后仍可打开，不能证明窗口存在。改用 GetConsoleWindow 真实句柄；普通测试父终端会掩盖 GUI 的行为，因此增加 DETACHED_PROCESS 测试宿主。该宿主下缺少生产标记时失败，修复后通过。生产超时仍为 3 秒，测试宿主/子进程独立 15/10 秒上限。

## 质量检查
已加载 trellis-check，复核 Vue→composable→command→原事务边界，没有新增密钥返回或配置直写。About 页面既有能力及数据保留说明仍符合本次缺陷修复，不改变产品边界。

## 最终验证证据（2026-12-12）

| 命令/范围 | 结果 |
| --- | --- |
| npx vitest run：release-config、ProviderList、useProviders | 37 项通过 |
| npx vitest run：ProvidersView、ConfirmDialog、AppNotification、ConnectionsView、CliProfilesView、UpdatePanel、style | 58 项通过；最终确认文案变更后 ProvidersView 18 项再通过 |
| npx vitest run：SettingsView、BackupsView、typed tauri service | 32 项通过（路径子串匹配额外执行发布控制台 service 的 6 项） |
| npm run typecheck | 退出 0 |
| npm run test:rust:provider-workflow | 10 项通过，含删除四文件精确恢复 |
| npm run test:rust:lib -- services::provider_service | 60 项通过 |
| npm run test:rust:lib -- connection_service_tests | 23 项通过 |
| cargo test -p codex-relay-core --test connection_workflow | 5 项通过 |
| npm run test:rust:path-safety | 3 项通过，临时默认路径哨兵不变 |
| cargo test -p codex-relay --lib | 48 项通过，1 个 ignored 为父测试显式调用的原生探测夹具 |
| cargo clippy -p codex-relay -p codex-relay-core --all-targets --all-features -- -D warnings | 退出 0 |
| cargo fmt --all --check、git diff --check | 退出 0 |
| npm run build:frontend | 退出 0；VueUse 依赖注释与 500 kB chunk 体积警告保留 |

全部 Cargo 命令使用 src-tauri/Cargo.toml 和 src-tauri/target。Rust 行为测试共 149 项、前端测试共 127 项（重跑不重复计数）。没有触发发布或工具链升级，不执行无关发布控制台/安装全量。

## 构建记录与限制

前端文件最后写入时间均为 2026-12-12 15:43:35（Asia/Shanghai）；实际文件如下（工作区内的构建产物，不进入 Git）：

| 绝对路径 | 字节 | SHA-256 |
| --- | --- | --- |
| D:\Kai\Project\unifyProject\codex-relay\dist\index.html | 453 | 1381cd4772a8f748a9330bd20e5bd936ff82052d33026696a5e14378cc608ccd |
| D:\Kai\Project\unifyProject\codex-relay\dist\assets\index-BhmsNZf2.css | 163188 | 5dfce202109d746b89baccfd4ab7a1e8e878a74639ac8ea4507171b63f8f097c |
| D:\Kai\Project\unifyProject\codex-relay\dist\assets\index-Cr2ZqIj0.js | 591129 | efd91848aaff80fc2d520115e882a76a34cc903a1c49e5817852ac3faee3da17 |

未生成或安装新版 EXE/NSIS，未发布 Release。Windows 闪窗验证为真实独立进程/窗口句柄测试；拖拽只验证配置及 DOM 行为，未宣称完成真实 WebView2 鼠标验收。

## Git 与数据边界

远端 HEAD 查询确认默认分支 main；本地 main 跟踪 origin/main，仅有 main 分支，本次无 worktree 或开发分支。git status --ignored 确认 dist/target/node_modules/dev-data 均被忽略；git ls-files 未发现真实认证/秘密存储或构建目录被跟踪。所有 fixture 都是明确 test-key-*-not-real。
