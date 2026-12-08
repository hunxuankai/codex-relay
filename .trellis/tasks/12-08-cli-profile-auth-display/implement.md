# 实施与验证记录

## 当前阶段

阶段 3：最低充分检查与规范同步完成，进入精确提交、任务归档、会话记录和最终 push。

## 有序清单

1. [x] 激活任务，加载前端、安全与测试规范。
2. [x] 切片一：双向不一致回填的失败测试 → 最小优先级修复 → 专项变绿。
3. [x] 切片二：扫描更新不覆盖草稿的失败测试 → 分离身份重置与只读回填 → 专项变绿。
4. [x] 覆盖晚到扫描、回退、目标切换、全局关联、保存与失败保留草稿，补页面消费者回归。
5. [x] Trellis check：检查全部改动、相关测试、类型与差异；更新认证回填规范。
6. [ ] 精确提交，归档当前任务，记录会话，普通 push 至已配置上游并核对 SHA。

## 检查选择

影响范围是一个共享关联组件的局部草稿同步，风险是错选方式、刷新丢草稿及全局关联回归。测试仅 mock typed IPC，不启动应用或访问真实配置。

- TDD：`npx vitest run src/components/connections/ConnectionBindingPanel.test.ts`。
- 最终专项：组件测试、`src/views/CliProfilesView.test.ts`、`src/views/ProvidersView.test.ts`、`src/composables/useConnections.test.ts`、`src/services/tauri.test.ts`。ProvidersView 是全局关联的直接消费者。
- 静态：`npm run typecheck`、`git diff --check`、精确暂存/敏感字段复核。
- 后端、发布、依赖和全局配置不变，不运行无关全量或构建。

## 检查点

- 切片一红：`npx vitest run src/components/connections/ConnectionBindingPanel.test.ts` 退出 1，2/2 因实际方式被旧绑定覆盖而失败。
- 切片一绿：只交换回填优先级后，同命令退出 0，2/2 通过（10.35 秒）。
- 切片二红：同命令退出 1，2 通过、1 失败；实际方式 prop 晚到把已编辑 Token/备用 Key 草稿重置成 envKey。
- 切片二绿：身份 watcher 移除方式，回填 watcher 同时监听目录与实际方式；同命令退出 0，3/3 通过（11.28 秒）。
- 边界测试首次 10 通过、1 失败：测试错误地要求一次成功刷新后保留上次保存错误；`useConnections.refresh` 现有契约会清空错误。调整为在失败后、刷新前核对错误，刷新后核对草稿，未修改生产错误处理。
- 组件 + 页面：`npx vitest run src/components/connections/ConnectionBindingPanel.test.ts src/views/CliProfilesView.test.ts` 退出 0，2 文件、23/23 通过（17.88 秒）。
- Context7：`/vuejs/core` 首次查询无匹配，改查官方指南 `/websites/vuejs_guide`，核对多来源 watch；指南未索引 3.5，返回当前文档。本次无依赖或工具链变更。
- 直接消费者：`npx vitest run src/views/ProvidersView.test.ts src/composables/useConnections.test.ts src/services/tauri.test.ts` 退出 0，4 文件、33/33 通过（19.87 秒）。路径过滤同时匹配 release-console 同名 service 文件，其额外 6 项通过；本任务相关 27 项。
- 类型检查首次退出 1：新测试对 Record 索引的展开被正确推断为可能缺少绑定字段。提取明确类型的只读 binding fixture，未使用类型压制。
- fixture 修正后：`npx vitest run src/components/connections/ConnectionBindingPanel.test.ts` 退出 0，11/11 通过（16.44 秒）；`npm run typecheck` 退出 0。
- 最终有效证据合计：6 文件、56 项测试（其中 50 项直接相关），类型检查及 `git diff --check` 通过。未改动运行时实现或其他测试输入，复用本任务已通过的页面/消费者结果。

## 规范与安全审查

- 更新 `.trellis/spec/security/profile-environment-credentials.md`，补充实际方式优先、缺失回退与草稿保护契约及回归断言。
- 未新增 IPC、秘密字段、依赖或布局；后端解析、迁移、事务和漂移拒绝不变。不需更新“关于”页面的产品能力说明。
- 所有测试只 mock typed Tauri 边界；未启动真实应用，未读取真实 Codex/Relay 用户数据或修改环境变量。
- `git ls-files` 未跟踪 auth/providers/preferences/profiles 数据文件，开发数据及构建目录继续忽略。本轮只提交明确列出的代码、测试、规范与任务材料。
- 远端 `git ls-remote --symref origin HEAD` 确认默认分支为 main；本地仅 main，跟踪 origin/main。直接在 main 完成，不创建待合并分支。
