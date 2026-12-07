# 实施计划与验证

## 当前阶段
核心实施、标准全量检查、两版官方CLI最终复核、720 CSS像素明暗验收与Debug构建均完成。临时CLI/Profile/预览目录已验证删除，进入提交与归档推送。前序低内存导致估时超出，失败与续接证据已保留。

## 行为切片
- [x] 1. 版本只解析不决定允许；必要参数检测准确且失败分类独立（单元 RED/GREEN）。
- [x] 2. 完整 catalog、stdin、隔离环境、额外工具关闭与单一子集契约（RED/GREEN）。
- [x] 3. 服务按环境/版本/能力/预检/Provider/清理顺序执行，返回阶段与缺失能力；早退零 Provider、取消/超时清理（RED/GREEN）。
- [x] 4. DTO/IPC/结果卡片与文档同步，保留 API 独立性、旧结果失效和键盘/窄屏（RED/GREEN）。
- [x] 5. 官方 0.144.4/0.174.0 摘要绑定的生产链隔离实测，正/负场景及路径哨兵。
- [x] 6. Trellis check、规范更新、npm run check、debug 测试版构建及 UI 验收；清理临时文件。
- [ ] 7. 精确提交、任务归档、会话日志、普通 push origin/main 并核对 SHA。

## 验证入口
- npm run test:rust:lib -- <filter>
- npm run test:rust:path-safety
- npm test -- src/components/ProviderAvailabilityPanel.test.ts src/composables/useProviderAvailability.test.ts src/services/tauri.test.ts src/views/AboutView.test.ts
- npm run check
- npm run build:debug（成对安全 Relay 覆盖）
- git diff --check

## 参考证据
`.trellis/tasks/archive/2026-12/12-07-codex-capability-feasibility/research/`。

## 边界
正式发布、真实 API 请求、用户安装操作均不在本轮范围。主会话 inline 实施/检查；无需第二套工作流。

## 本轮证据与检查点
- 版本解析 RED 因 0.174.0 被 UnsupportedVersion 拒绝；移除精确匹配后 GREEN。帮助参数解析 RED 因正文/前缀误命中，精确选项定义检测后 GREEN。
- 配置/环境/工具子集切片 RED 4 项：catalog、stdin、环境代理、子集；实现后基础设施 34 项通过。
- 能力缺失服务切片 RED 返回 CODEX_PROCESS_FAILED；正式能力门禁接入后 GREEN，已检测版本保留、执行回合计数为 0。服务专项 11 项通过。
- UI RED 3 项缺少 CLI/阶段/能力提示；接入后因旧文案断言残留失败一次，调整描述后 39 项专项通过。
- 官方包首次下载 TLS code 35；复用已完成分段的一次有界重试通过，两版资产及二进制摘要与研究记录一致。
- 官方 CLI 用例首次选择路径因 Windows 普通/规范路径前缀差异被安全保护拒绝，修正双阶段检查后进入实际生产链。
- 0.174.0 正常、工具拦截、401、不完整流通过；首次取消场景未等到上游请求，保留失败。加早退阶段诊断后单独取消场景通过（stage=provider, Cancelled, cleanup），最终会再完整运行。
- 当前补充等待预检报告时的取消、未知工具/输出、非法配置和超时分类回归。
- 预检报告等待取消 RED：等待 15.46 秒后返回 Unsupported；改为 25ms 条件轮询取消与共享阶段预算后，三个相关测试 0.37 秒通过。失败进程给 250ms 报告收尾；真实 gateway 等待同样受剩余预算与取消限制。
- 官方 0.144.4 完整正常/工具/401/不完整/取消五场景退出 0；0.174.0 三轮连续五场景（15 次）退出 0，每次均验证版本/帮助/预检/真实回合四次进程调用、临时配置哨兵、上游单请求和显式清理。早期两次本机回环预检失败未获得完整传输原因，保留为环境/间歇性限制，不声称其根因已修复。
- 界面在隔离 Vue 夹具中验证浅/暗主题、缺失能力、版本/阶段、按钮启动和 Enter 取消；无控制台错误。浏览器缩放 90% 导致 720 设备像素实际为 800 CSS 像素，720 CSS 布局调试连接超时，暂未计为该尺寸通过。
- 完整 check 首轮因 ProvidersView 旧文案断言失败，已同步。次轮出现重型 PowerShell 测试与 Vitest onTaskUpdate 超时；本机可用内存约 1.4GB。停止预览后 Sandbox 七项串行通过，release-request 单独连续 6–8 秒仍超过外层默认5秒，但子进程预算本来20秒；将此单测外层对齐20秒，安全断言不变。
- 当前以与 npm run check 相同的全部步骤串行运行前端（1 worker），Rust 构建 jobs=2；项目默认4 worker配置不变。额外改动仅 src/release-request.test.ts 的测试预算，纳入本任务验收收尾范围。

## 当前验收环境与续接
- 本机可用内存多次只有约0.5–1GB；默认4 worker和串行1 worker全量前端均出现既有PowerShell测试超时及onTaskUpdate超时。不能把这些运行计为全量通过。
- 已按用户长期授权发送一次WxPusher资源处理通知，HTTP200、顶层及目标码校验通过；用户待处理事项为关闭不需要的应用/其他任务并释放几GB内存。同一事项不重复通知。
- 本轮Rust检查命令session 65282仍在后台编译/运行，日志为artifacts/codex-gate-rust-tests.log。先检查其实际退出与日志，不重复并发启动Cargo。
- 最新安全补强（测试构建不回退用户PATH）及其单测发生在本轮编译过程中；需在后续检查最终源码的fmt/Clippy和core测试，不能用更早Clippy结果代替。
- 前端完整分批运行器已准备在artifacts/codex-gate-front-batches.py（保持全部文件和原断言）；尚未运行。release-console独立类型/测试步骤尚待最终执行。
- 另外两个重型包装测试使用明确测试预算：release-request外层20秒；release-console-structure原生命令分别10/20秒、外层30秒。后者在分批全量中待验证，产品脚本逻辑未改。
- 最小宽度独立截图和debug测试版构建尚未完成；现有浏览器验收只证明800 CSS像素、明暗主题与按钮/Enter取消。
- 官方独立CLI临时根保留用于后续复核，位置在忽略文件artifacts/codex-capability-root.txt；不要读取用户安装。预览Vite服务已停止。尚无Git提交/暂存/推送，不得归档完成任务。

## 2026-12-08 续接验收
- 用户回复继续，复查可用内存约5.5GB；后台session65282退出0，上一轮Rust全套已完成。仍对最终源码运行标准 `npm run check`，不依赖旧版编译结果。
- 标准全量目前前端335项、发布控制台107项、类型检查、依赖图、fmt与Clippy通过，Rust全量继续执行。
- 使用独立临时Edge headless profile补齐720 CSS像素截图，浅/暗两种模式均exit0，DOM记录innerWidth=scrollWidth=720且主题符合预期，实际图片无横向裁切。初次window-size720实测696，按实际窗口差调整为744后得到720；不将初次错误尺寸当通过。
- IPC fixture修正为API结果diagnostics=null，Codex fixture显式携带版本/阶段/缺失能力；新增返回值断言。
- 最终标准 `npm run check` 退出0：Trellis8、前端335、发布控制台107、Rust474项通过，0失败；默认忽略的官方CLI用例已经独立逐版执行，另一个既有嵌套check用例未额外执行。
- 最终官方CLI复核：0.144.4全五场景42.34秒、0.174.0全五场景39.03秒，均退出0，诊断分类、隔离与清理断言全部成立；见research/official-cli-evidence.json。
- `npm run build:debug` 退出0，前端11.36秒、Rust54.60秒。实际产物大小/时间/SHA-256见research/build-evidence.json。Vite保留506.64kB主chunk的体积提示，不影响构建；未执行安装/升级/签名/公开发布。
- 最后IPC测试15项通过；差异/秘密检查通过。官方CLI与独立浏览器profile所在临时根、预览目录和定位指针已清理，核验无实验进程；保留截图、验证日志与Debug测试版作为本次产物。
- 提交范围包含核心能力门禁/诊断/UI、回归测试、两个PowerShell测试包装预算一致性修正、README/规范和任务材料。仅main分支，无开发分支合并/删除事项；提交与最终普通push按既有授权完成，最终SHA核验保留在会话输出。
