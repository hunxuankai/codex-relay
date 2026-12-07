# 技术设计

## 运行顺序
用户确认 → 只读目标解析 → 临时布局与受管策略 → 隔离版本探测 → exec 帮助精确参数检测 → 实际回环预检 → 受监控 gateway 正常回合 → 验证进程及输出 → 显式清理 → 会话结果。
任何早退都在清理后形成结果；真实 key 仅由 gateway 注入上游 Header。版本是受限 ASCII semver 风格字符串，不能反射任意 CLI 输出。

## 模块职责
- codex_runner：版本格式解析、固定必要参数检测、完整纯文本 catalog、统一 stdin/参数/环境构造。
- codex_process：沿用 SafeProcessRunner；CodexInvocation 增加有界 stdin，Debug 仅显示长度，版本/help 无 stdin。
- codex_preflight：单一工具契约为已知集合的无重复子集；gateway 复用，不复制不同规则。
- ProviderAvailabilityService：依次协调能力、实际预检和 Provider 阶段；所有路径持有布局至显式 cleanup。不会缓存成功判断跨 CLI 变更。
- ProviderAvailabilityResult：增加可选 codexDiagnostics，含 stage 枚举及仅来自本地固定参数表的 missingCapabilities。旧/API 数据缺省为空。
- ProviderAvailabilityPanel：已有 props 驱动结果，新增阶段中文标签与缺失参数；不新增全局状态。useProviderAvailability 保持取消与旧结果失效责任。AboutView/README 同步用户契约。

## 错误契约
阶段包括 environment、cliDetection、capabilities、preflight、provider、cleanup、completed。缺 CLI 与版本输出失败保持独立；能力缺失返回 unsupported 与固定参数列表；preflight 失败保留具体阶段及已知安全类别，绝不反射原始 stdout/stderr。Provider HTTP/网络/响应错误仍按现有类别。取消保持 cancelled，清理失败优先暴露 cleanup。

## 能力与安全
必要选项来自 exec --help 的参数定义 token 精确匹配，不能被正文或前缀误命中。help 不作为安全证明，后续实际预检不可跳过。补齐 catalog、显式关闭 multi_agent/goals、stdin '-'、request/stream retries=0 已有两版研究证据。
临时环境覆盖 USERPROFILE/HOME/APPDATA/LOCALAPPDATA/CODEX_HOME/CODEX_SQLITE_HOME/TEMP/TMP 及成对 Relay 根；继承环境继续最小化，探测阶段不接触真实用户安装。
工具子集仅允许 update_plan/view_image 且 function 类型，无重复；任意工具调用仍由 gateway 在到达 CLI 前拒绝。新 usage 元数据可忽略既有未消费字段，未知事件/未知工具不放行。

## 测试与交付
测试先红后绿，复用原有 fake process / loopback 协作者；额外提供显式 opt-in 官方 CLI 检查入口，要求临时 exe 路径与 SHA-256 并拒绝用户安装，不纳入默认套件自动下载。
两版官方 CLI 下载和运行在安全临时目录；测试真实 production service 链，覆盖正常、恶意工具、未完整响应等。UI 用隔离 mock/临时数据验证，不打开生产状态。构建 debug --no-bundle，不触发更新、签名或安装。单主分支工作，用户已授权提交推送。
