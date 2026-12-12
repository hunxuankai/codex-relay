# 引用一致性实施与验证记录

## 当前进度

- 续接会话 `01a269ca-5049-73a0-9326-76e149b37559`：会话工具只返回中断状态，已依据持久化任务恢复，并将当前精确会话指针绑定到本任务；没有重新访问本机业务配置。
- 已确认 `rust-clippy-final.log` 包含 core 与主应用严格检查成功记录。因上一检查点缺少可复核的全部输入摘要，最终验证已记录当前源文件/依赖/工具链摘要并补跑相关范围，保留原失败记录。
- 最终审查发现定位 watcher 在列表/扫描刷新时重复选择及聚焦。全局与 CLI 各有真实红色回归，已改为每次目标请求只定位一次；仅重新验证受影响前端，后端成功证据不失效。
- 2026-12-12：继续用户已批准的 `in_progress` 任务，主会话 inline 完成实施和检查，不重新规划、不重复请求实施许可。
- 当前在 `main`，已配置上游 `origin/main`；远端 `HEAD` 已确认为 `refs/heads/main`。仅一个本地分支/工作树，无需额外合并或删除分支。
- 现有跨会话未提交实现已完整保留，并补齐审查发现的遗漏；必要检查及最终审查已通过，工作提交 `ff61726ba4c636df6e5ef92342f57dbcc3e23235` 已进入 main；当前进入归档、会话日志与最终推送。

## 已完成

- B1/B2：运行时 `referenceStates` 区分正常、目标缺失、配置变化和无法核验。登记不被健康投影过滤；四文件一致读取、CLI 解析来源与目标指纹复核、认证/专用变量核对保持只读。
- B3/B4：缺失清理由原磁盘偏好生成有限变更；共享锁内、写前和写后复核目标。共享 300 秒单次会话跨 command 克隆有效；同目标重新准备能使已经排队的旧请求失效。
- B5/B6：显式重新关联仅更新当前入口，支持 Token/env 切换和继承路由隔离，保留未知字段/其他入口/旧变量；文件及 KTM 用户变量复用完整事务、统一备份、回读与可验证补偿。
- 只有格式/注释改变、实际受管字段匹配时，接受新指纹并保留运行文件原字节；Profile 仍参与前后校验和备份。
- B7：连接卡片、全局详情、CLI 摘要一致显示异常；展示登记数/需处理数、准确删除指引、安全认证差异及明确确认。读取失败撤下旧目录结果；缺少核对投影不冒充正常关联。
- 正常引用定位已落地：App 编排页面，指定全局 Provider 详情或滚动/聚焦具体 CLI 卡片；不再只有文档承诺。
- 处理框默认聚焦“保留现状”，冲突后重新核对保留合法草稿，晚响应失效；成功移除触发按钮时回到所属卡片。窄窗口正文滚动，底部确认可达。
- 新增目标名称投影若包含已知档案 Key 会隐藏名称，列表与准备 DTO 均有不回显回归。
- About 能力说明已同步；新增长期引用处理契约及索引，并补事务规范链接。

## 关键决策

- 用户已审阅并批准统一治理缺失与漂移；本轮不再访问真实用户配置，不清理真实登记，不发布安装包。
- 登记关系与健康状态分开，异常仍保护共享档案与条目。刷新不写回；普通保存不放宽冲突保护。
- 全局其他认证组合（env、配置内 Token、认证 Header 等）无法由本处理边界安全接管，显示无法核验，禁止假称修复成功。
- 同目标新会话必须撤销锁内仍排队的旧请求，因此消费身份保留至淘汰；过期/重复仍拒绝。
- 环境暂存尚未提交时，不能用只读已提交用户变量的检查器验证新值。业务 validator 验证文件和路由；暂存、提交与回读由协调器完成。
- 风险为跨层 DTO、认证继承/凭据、会话竞态与事务。按 verification.md 选择受影响模块完整套件、直接消费者、路径/回滚、前端回归、类型及主应用宏编译；不触发全仓或发布门禁。

## 验证证据

此前 31/39 项通过记录缺少可核对输入摘要，本轮未直接复用。以下均为本轮实际运行。

- `npm run check:rust-dev-env`：通过，无普通 Tauri dev watcher；布局仅运行前端 Vite。
- `cargo test ... -p codex-relay-core --lib connection`：37 通过。
- `cargo test ... -p codex-relay-core --lib cli_profile`：24 通过，1 忽略。忽略的是需显式 `CODEX_RELAY_PROFILE_CONTRACT_EXE` 的真实 CLI 契约；未运行用户 Codex。
- `cargo test ... -p codex-relay-core --lib provider_service`：60 通过。
- `cargo test ... -p codex-relay-core --lib transaction_service`：20 通过，包含排队后重现与会话替换。
- `cargo test ... --test connection_workflow --test provider_workflow --test path_safety`：分别 5/10/3 通过。路径测试使用临时默认路径哨兵，不读取真实目录。
- 最后静态清理后 `cargo test ... --lib connection_reference_tests`：11 通过；其余模块输入未变，仅删冗余 unit 表达式，复用上述相关结果。
- 前端：`npx vitest run src/components/connections src/composables/useConnections.test.ts src/services/connection.test.ts src/services/tauri.test.ts src/views/ConnectionsView.test.ts src/views/CliProfilesView.test.ts src/views/ProvidersView.test.ts src/views/AboutView.test.ts src/App.test.ts --exclude 'tools/**'`：13 文件、105 项通过。
- `npm run typecheck`：通过。首次因测试对 `get()` 结果冗余调用 `.exists()` 报 TS2339，已改为用户可见文本断言后通过。
- `npm run build:frontend`：退出 0；仅保留依赖 PURE 注解和 500 kB chunk 提示，最终已核验生产包剥离预览模块。
- Rust `fmt --check`：通过；Clippy 首次发现新模块两处冗余 `()`，已移除，不 suppress。受影响 core 与 Tauri 主包的严格 Clippy 重跑通过。
- 日志保留在忽略的 `.trellis/.runtime/connection-reference-verification/`，不将生成日志或构建目录纳入提交。

### 红绿证据与实际失败

- 全局其他认证组合初始错误返回 Matched → 新回归红灯 → 修复后通过。
- 已消费但仍排队的会话被新准备替换后仍执行清理 → 锁内回归红灯 → 保留会话身份后通过，无新备份/偏好写入。
- 目录解析与目标观察混用、格式匹配仍重写、刷新失败仍保留旧目录、缺少投影仍显示正常、目标名称回显已知 Key：分别补红色回归并修复。
- 组合专项首次 42 通过/2 失败：旧格式夹具 Key ID 非法；免重写使原认证故障用例不再触发写入。改为合法 legacy-default，并显式制造当前认证差异，保留原断言。
- 曾将环境已提交值检查用于 KTM 提交前验证，env 修复专项失败并验证回滚；修正阶段边界后 11 项引用专项通过。
- 一次路径筛选额外命中发布控制台同名 App.test.ts，额外 22 项通过；最终专项明确排除 tools/**，不重复扩大范围。
- 读取大批规范时工具输出截断，改为分段读取；一次读取不存在的独立 CliProfileList.test.ts 及 Windows 上字面通配路径的 rg 返回路径错误，已改为仓库文件发现与实际消费者测试。

### 隔离预览证据

- 使用 Browser 技能、`npm run dev:frontend -- --host 127.0.0.1 --port 1420 --strictPort` 与 `?preview=references`，仅虚构 `.example.test`/假 Key 数据，无真实 Tauri 文件写入。
- 900×620：六卡片、两列，document clientWidth/scrollWidth 均 900；各卡片 clientHeight=scrollHeight、clientWidth=scrollWidth，长引用可换行。
- 520×620：页面宽度 520/520、表单一列。初始对话框 bottom=630.375 超出 620，修复为正文滚动后 bottom=593，确认按钮 bottom=576。
- 通过明确确认完成虚构重新关联和缺失清理，登记/需处理数随权威结果更新；清理不移除档案。成功后焦点落到带名称的所属档案卡片；全局定位显示 provider-b 详情，CLI 定位聚焦 fallback-staging-env。
- 首次导航等待超时但页面实际加载；检查 DOM 后继续。一次裁剪截图 Page.captureScreenshot 5 秒超时，普通截图成功；一次点击 deadline 在核对矩形/命中元素后重试成功。未将工具失败算作验证通过。
- 最终暗色、取消与 Escape 均通过；窗口覆盖已重置，测试页面关闭，Vite 会话已显式结束（Ctrl+C 退出 1 为停止开发服务，不计作构建/测试失败）。

## 下一步

1. 主会话 Trellis check、验收矩阵与规范同步已完成；提交前复核精确暂存差异及秘密扫描。
2. 精确提交本任务 → Trellis 归档提交 → 会话日志提交 → 普通推送 origin/main，并验证本地/上游/远端 HEAD 一致。

## 尚未解决的问题

- 无需新的用户决定。
- 不把本轮相关检查称为全量；不声称真实 CLI 回合、原生安装、签名或发布成功。

## 最终验收矩阵

| 验收 | 实际证据 |
| --- | --- |
| P1 | connection_reference_tests 的只读四状态、目录/目标观察一致性、安全名称测试；connection 工作流 |
| P2 | 缺失全局/CLI 清理、旧投影/备份恢复；共享锁排队后重现及新会话撤销测试 |
| P3 | typed service/DTO、三个界面与处理对话框；普通保存冲突、单次/过期会话专项 |
| P4 | 两种认证、继承路由隔离、环境漂移、auth 故障注入精确回滚；transaction_service 协调器及 ROLLBACK_INCOMPLETE |
| P5 | ConnectionsView/ConnectionBindingPanel/CliProfilesView/ProvidersView/App 测试；900×620 与 520×620 隔离预览 |
| P6 | connection_workflow/provider_workflow/path_safety、旧格式兼容和双存储保留；Git/fixture/新增 DTO 秘密审查 |

### 最终命令与证据复用

- 核验时工具链：rustc 1.97.1 (8bab26f4f 2026-07-14), clippy 0.1.97 (8bab26f4f6 2026-07-14), v22.20.0, 10.9.3。
- 最终输入共 283 个源文件/测试/依赖/配置，摘要 `a72cceb664b1528c8785f636ab959e7cbad8988583394db6ecffe03bf37536b4`；详细 SHA-256 清单在忽略的 `delivery-inputs.json`。
- 原输入摘要 `0f29785c97a8598946c49a888df0db38ebd24f06ef94ef3d50b2c566ffda5c14` 到最终仅四个前端输入变化：`CliProfileList.vue`、`CliProfilesView.test.ts`、`ProvidersView.vue`、`ProvidersView.test.ts`。后端输入完全未变，不重跑成功后端。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --lib connection`：退出 0；7.09 秒；    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.29s / test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 263 filtered out; finished in 4.68s。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --lib cli_profile`：退出 0；1.59 秒；    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.61s / test result: ok. 24 passed; 0 failed; 1 ignored; 0 measured; 275 filtered out; finished in 0.86s。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --lib provider_service`：退出 0；2.36 秒；    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.60s / test result: ok. 60 passed; 0 failed; 0 ignored; 0 measured; 240 filtered out; finished in 1.66s。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --lib transaction_service`：退出 0；1.52 秒；    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.52s / test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 280 filtered out; finished in 0.85s。
- `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --test connection_workflow --test provider_workflow --test path_safety`：退出 0；37.13 秒；    Finished `test` profile [unoptimized + debuginfo] target(s) in 31.22s / test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.78s / test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.73s / test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.10s。
- `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`：退出 0；4.55 秒；。
- `cargo clippy --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core -p codex-relay --all-targets --all-features -- -D warnings`：退出 0；3.62 秒；    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.25s。
- 前端首次专项（完整命令见上文及 final-frontend-results.json）：13 文件 105 项，退出 0；测试完成后日志包装器因 GBK 不能输出勾号而退出 1。已使用 UTF-8 输出补跑后续检查，没有把包装器失败算作全流程成功。
- 最后定位修复：`npx vitest run src/views/CliProfilesView.test.ts src/views/ProvidersView.test.ts src/App.test.ts --exclude tools/**`：3 文件 49 项通过；其余 10 文件 58 项输入未变，复用首次结果。合计当前版本 13 文件 107 项通过。
- 两个定位测试分别确认旧实现在列表/扫描刷新后选中或聚焦旧目标而失败；最小修复后全部 49 项通过。CLI 首次测试使用了相同对象，未触发扫描变化，已改为后端返回新对象后得到预期红灯。
- 最终 `npm run typecheck`：退出 0，12.57 秒；最终 `npm run build:frontend`：退出 0，11.98 秒。生产包不含 mockTauriPreview/installPreviewMock 或引用预览特有 fixture。构建仅保留依赖 PURE 注解及大于 500 kB chunk 提示。
- `npm run check:rust-dev-env` 和 `git diff --check` 均通过。没有修改全局构建/测试配置或依赖，不触发全仓/发布门禁。
- 普通列表和修复输入/输出均没有新增密钥正文；高置信前缀、私钥及认证字面量扫描 45 个待交付文件无命中；OPENAI_API_KEY/Authorization/Bearer 使用只涉及后端秘密边界、字段名或明确 test-key-*-not-real 夹具。开发数据、认证文件、备份、node_modules、dist 和 target 均未跟踪。

### 最终界面观察

- 暗色 900×620：6 卡片，页面 clientWidth/scrollWidth 为 900/900；各卡片宽高均无内部溢出。
- 暗色 520×620：页面宽 520/520；表单单列，正文可滚动，实际弹窗矩形 top=27、bottom=593、width=486；确认按钮 bottom=576。默认焦点为“保留现状”。调整窗口后首帧截图尚未重排，随后读取实际样式和新截图确认稳定布局，不把旧帧当作最终证据。
- “保留现状”与普通 Escape 均保持 work-primary-prod 的配置变化状态及登记 5/需处理 4，关闭后焦点返回处理按钮。
- 最终代码全局定位显示 provider-b 详情，CLI 定位聚焦 fallback-staging-env；窗口覆盖已重置、页面关闭、Vite 已停止。

### 最终前端产物

| 实际绝对路径 | 字节数 | 最后写入时间 | SHA-256 |
| --- | ---: | --- | --- |
| `D:\Kai\Project\unifyProject\codex-relay\dist\assets\index-8zF3x9Up.js` | 604588 | 2026-12-12T23:47:22.585749+08:00 | `0de2331f6f6369dff4b225a082a8aa41231cd5fd444dca70dce25a900a2613d8` |
| `D:\Kai\Project\unifyProject\codex-relay\dist\assets\index-OUzxXzUf.css` | 163987 | 2026-12-12T23:47:22.585749+08:00 | `d813648d43936cb9b030a72a5136c0bbe13c3affab30b39a78cc70943ecc67ac` |
| `D:\Kai\Project\unifyProject\codex-relay\dist\index.html` | 453 | 2026-12-12T23:47:22.585749+08:00 | `bef58d7bbba65bf68b4d41e87f2ea4711016629fa4eaacc23e9c23f643900008` |

### Trellis check 结论

- 主会话已审查任务全部差异：Rust → command → typed IPC → composable → 三个界面及 App 定位贯通；共享实例/事务锁/回滚与旧数据保留边界符合规范。
- 新增长期规范 connection-reference-consistency.md（七节完整契约），项目和事务索引均链接；最终定位的一次性行为同步进该规范。About 的用户可见能力说明与测试同步。
- 必要测试、静态检查及前端构建通过；输入摘要在提交前再次复核。没有运行真实用户 Codex、原生安装、签名或发布，不声称这些行为成功。
- 当前没有产品决定或代码阻塞；剩余为工作提交、任务归档、会话日志和普通 push 的交付步骤。

## 工作提交检查点

- `ff61726ba4c636df6e5ef92342f57dbcc3e23235`：`feat(connections): 核对并处理失效与漂移关联`，精确提交 40 个工作文件；`git diff --cached --check` 与暂存秘密扫描通过。
- 提交后仅剩本任务材料未跟踪，交由 Trellis archive 自动提交；没有并行任务或需保留的非主分支。
- 本检查点不声称最终 push 已完成；归档/会话日志提交及远端 SHA 核验记录由会话日志、Git 历史和最终交付提供。
