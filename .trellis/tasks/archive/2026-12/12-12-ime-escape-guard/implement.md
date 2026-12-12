# 实施记录

## 范围与方案

- 用户请求：排查并优化弹窗内输入法组词时按 Esc 误关闭的行为。
- 根因：当前 Element Plus 2.14.3 的 useEscapeKeydown 在 document 冒泡阶段处理 Esc，未判断 IME 组合状态；弹窗的 before-close 也不提供键盘事件。
- 在 App 根部启用单一 useImeEscapeGuard composable，以捕获阶段跟踪组合输入，只阻止 IME Esc 继续传播，不调用 preventDefault，保留输入法默认取消行为。
- composable 负责键盘与组合状态及监听清理；App 仅安装保护；原有弹窗 props/emits、草稿与业务动作不变。
- 普通 Esc 交还组件原有处理；不增加关闭确认或额外操作流程。

## 顺序与检查

1. 为真实 ElDialog 与应用安装边界补充失败回归测试。
2. 实现共享保护，覆盖原生组合标志、compositionstart 回退、229 兼容键码、重复按键与焦点清理。
3. 按 trellis-check 检查，更新前端键盘长期规范。
4. 精确暂存并提交、归档、记录会话，普通推送并核验 origin/main。

## 验证范围

共享前端键盘保护 → 风险为误拦普通 Esc、组合结束后状态残留、卸载监听泄漏 → 运行 composable 完整套件、App 和全部直接弹窗组件回归、主前端类型检查、git diff --check。自动验证不启动 Tauri 或接触真实配置。没有发布、依赖或全局构建配置变更，不触发无关后端/发布控制台全量。

## 进度

- 已加载相关前端、测试、安全和工作流规范，并核对当前安装依赖源码与官方文档。
- 已完成红/绿切片：App + 真实 ProviderEditor 复现；isComposing 基础保护；compositionstart 回退；keyCode 229 回退；同次 Esc repeat 保护；focusout 清理；window blur 清理。各切片均先出现目标断言失败，再实施至专项通过。
- 首次 App 测试仅依赖取消 emit，因默认 Transition stub 不执行真实关闭钩子，先暴露测试观察边界不充分；启用真实 transition 并通过 ElDialog 公开 close 事件观察后，已确认输入法 Esc 的真实误关闭失败，再实施修复。
- 补充回归：普通 key/code Esc、输入法默认行为未被 preventDefault、Enter 等其他按键、显式关闭按钮和卸载监听清理。
- 当前：实现、Trellis check 和规范更新已完成。
- 下一步：精确提交、归档、会话记录和 origin/main 推送核验。

## 验证证据与审查

- `npx vitest run src/composables/useImeEscapeGuard.test.ts`：11/11 通过。
- 最终审查将 isComposing 用例调整为不派发 compositionstart，独立证明该标记本身有效；仅测试输入变化，随后同一专项再次 11/11 通过。生产代码与其他测试输入未变，复用下述消费者回归及类型检查。
- `npx vitest run src/App.test.ts src/composables/useImeEscapeGuard.test.ts src/components src/views/ProvidersView.test.ts src/views/ConnectionsView.test.ts src/views/CliProfilesView.test.ts`：退出 0，41 文件、218 测试通过，81.40 秒。Vitest 路径子串匹配同时选中了发布控制台的组件与 App 测试；保留本次成功证据，不重复运行。
- `npm run typecheck`：退出 0，无类型错误。
- `git diff --check`：退出 0；仅现有 Git LF/CRLF 转换提示。
- 已逐项审查：根部唯一保护、capture 先于 ElDialog 冒泡关闭、无 preventDefault、非 Esc 透传、busy/显式关闭沿用原规则、全部监听卸载清理、无新依赖/IPC/配置写入/真实密钥。
- `.trellis/spec/frontend/accessibility.md` 已同步 IME 优先规则及真实 ElDialog 测试观察边界；About 产品定位/配置/安全契约未改变，无需修改。
- 验证边界：合成组合与键盘事件验证实际 Element Plus 组件逻辑，未启动 Tauri，未进行 Windows 原生输入法候选窗口实机验证，也未生成新安装包。
- 本次在既有 main 分支直接开发，当前仅有 main，无新增开发分支或 worktree 需合并清理。
