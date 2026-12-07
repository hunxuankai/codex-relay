# 实施验证记录

## 生产行为
- 版本只做受限格式解析与诊断，不再与 0.144.4 精确比较。
- 必需参数检测、完整 catalog、禁用 multi_agent/goals、stdin 提示、临时用户路径、工具子集与零重试已接入正式执行链。
- 结果新增可选 codexDiagnostics；界面显示 CLI 版本、结束阶段、缺失参数及 Provider HTTP 状态。
- 预检等待取消回归首次等待 15 秒并误返回 Unsupported；现已改为检查取消与剩余预算，测试通过。

## TDD 与专项
- 版本解析、参数定义准确匹配、完整目录/stdin/环境/工具子集、能力缺失零回合、UI 诊断均有本轮 RED/GREEN 证据。
- 初期基础设施专项 34 项、服务专项 11 项、前端专项 39 项通过；新增预检失败矩阵与取消回归 3 项通过。
- Rust DTO 回归覆盖 camelCase 与旧结果缺省；版本失败不会回显任意 CLI 输出。

## 官方 CLI 验证
- 发行包与二进制摘要见 research/artifacts.json。官方下载到系统临时目录，不读取用户真实安装或认证。
- 显式 ignored 官方验证用例经生产 SystemCodexRuntime 与 ProviderAvailabilityService，调用次序为版本、帮助、回环预检、受监控真实回合。
- 0.144.4 最终五场景通过；0.174.0 三轮连续五场景通过（共15次）。场景为正常、上游工具调用、401、不完整 SSE 和收到上游请求后的取消。
- 每次检查临时路径覆盖、故意损坏的临时 config.toml 未被读取、默认目录哨兵不变、真实配置夹具字节不变、上游单请求和临时根已删除。
- 早期官方测试包含 Windows 规范路径比较失败和本机回环预检间歇性失败，随后修正路径验证、增加阶段诊断与失败报告收尾预算。后续复核通过；未获取足够传输证据证明所有早期网络失败的根因，不将其抹除或声称永久修复。

## 界面验收
- 浏览器隔离夹具直接加载正式 ProviderAvailabilityPanel，使用模拟 props/事件，不调用真实后端。
- 已观察浅色/暗色下版本、阶段与缺失参数清晰可读，运行按钮触发事件、Enter 取消后显示已取消及安全预检阶段，控制台无 error/warn。
- 最初 browser viewport=720 被用户90%缩放折算为800 CSS像素，已从 Page.getLayoutMetrics 核实；不能当成720 CSS像素验收。后续插件调试连接失效，最小宽度截图需独立环境补证。
- 安装版正在运行，因此未启动另一个相同 identifier 的测试版去干扰用户真实实例。构建和组件验收不能宣称安装/真实供应商请求已通过。

## 全量检查中的环境问题
- 第一轮 npm run check 发现 ProvidersView 的旧文案断言，已同步。
- 第二轮因本机低可用内存出现既有 PowerShell 重型测试和 Vitest onTaskUpdate 超时；记录当时可用约0.7–1.8GB。
- 单独串行 Sandbox 7项通过。release-request 的子进程本来允许20秒，测试外层默认5秒；连续实际6–8秒导致外层超时。对齐该单测外层为20秒，安全断言保持原样。
- 最终使用与 npm run check 相同的全部步骤，前端1 worker、Rust jobs=2，项目默认并发4保持不变；最终退出码与统计将在完成后追加。

## 2026-12-08 最终标准检查

- 用户释放资源后，可用内存约5.5GB；重新运行默认4 worker的标准 `npm run check`，退出0。
- Trellis：8项通过；主前端：59文件/335项通过；发布控制台：17文件/107项通过；两套类型检查通过。
- Rust：依赖图、fmt、workspace全目标Clippy通过；完整测试474项通过、0失败、2项默认忽略。
  其中新增官方CLI用例按要求单独显式运行；另一项是原有“通过生产后端再执行完整check”的重型嵌套用例。
- 本轮最终Clippy用时28.19秒，Rust test编译1分39秒。前序低内存超时和曾使用的串行尝试保留为失败，未作为成功证据。
- API/Codex IPC fixture已分开，明确断言API诊断为空、Codex版本和阶段/缺失参数透传，随标准套件验证。

## 最小宽度视觉补证

- 用独立临时Edge headless profile直接加载正式组件，保留隔离props/事件；不连接用户浏览器。
- DOM实际记录 `innerWidth=720`、`documentElement.scrollWidth=720`；light/dark分别匹配，截图人工观察无横向裁切，CLI版本/阶段/缺失参数完整可读。
- 画面和SHA-256见 `research/ui-evidence.json` 及忽略目录的对应PNG。首次窗口720得到696 CSS像素，调整后实测720；错误尺寸不计成功。
- 前序已完成运行按钮和Enter取消交互，控制台无error/warn；本轮视觉补证不冒充安装版验收。

## 最终生产链与构建交付

- `official_cli_runs_complete_service_contract -- --ignored --nocapture` 最终两版各运行一次完整五场景，均退出0。0.144.4执行42.34秒，0.174.0执行39.03秒；分类/耗时/清理投影见 `research/official-cli-evidence.json`。
- `npm run build:debug` 退出0，生成 `src-tauri/target/debug/CodexRelay.exe`（29,852,160字节），SHA-256 `39f7fa453a7553976edd32873c6311c2ddf6441477f9c282b864865fbc5cb734`。原始主机时间和构建信息见 `research/build-evidence.json`。
- Vite报告主chunk 506.64kB超过500kB提示，前端构建成功；没有放宽chunk上限或引入额外拆包改动。
- 最后IPC专项15项通过；真实用户目录未用于开发验证。独立官方下载CLI、临时用户/Home/浏览器profile和预览目录清理验证成功，实验进程为0。
- 保留Debug产物、截图与忽略目录日志；未安装、未替换正在运行的正式版、未进行真实供应商计费请求、未公开发布或生成安装包。
