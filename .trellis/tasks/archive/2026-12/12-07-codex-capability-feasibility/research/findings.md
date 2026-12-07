# Codex CLI 能力预检实验结论

## 结论

“能力检测 + 本机隔离预检 + 受监控转发”在本轮两个官方 Windows CLI 上可行。验证版本为 0.144.4 和 0.174.0；统一研究适配器没有按版本号分支。原有版本字符串门禁会拒绝 0.174.0，但适配后的实际回合可以通过。

这不是简单删除版本判断：当前生产配置在两个官方二进制上均存在额外问题。正式功能仍保持原样，下一步实施必须把这些问题一起处理。原型在预检失败时停止该二进制后续场景；实验根限制为系统临时目录中的专用直接子目录。加固后的最终入口已实际复跑通过。

## 发行包与复现

- 查询时间：2026-12-07；官方 GitHub latest 指向 `rust-v0.174.0`，发布于 2026-12-04。
- 旧版 `rust-v0.144.4` 与新版均从 `openai/codex` 官方 release 下载；压缩资产及解压二进制 SHA-256 见 `artifacts.json`。最终运行器每次启动前复核二进制摘要。
- `download_clis.py` 使用官方 `download-manifest.json`、有界分段下载和 Python 3.14 zstd；不调用用户安装，不复制真实配置。
- 为重现未适配结果，`python <research>/stage_probe.py` 生成临时 examples；为重现工具子集适配，增加 `--subset`。
- 执行：`cargo run --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --example capability_probe -- <实验临时根> matrix`。
- `matrix` 模式先探测必要参数并实际运行预检，再运行正常/恶意工具/未知工具/非法配置/不完整响应场景。子进程使用现有 `SafeProcessRunner`、Windows Job Object、30 秒上限及 1 MiB 输出限制。
- 研究入口只包含任务级适配；正式 core 文件没有修改。临时 examples 不应提交或作为生产入口；执行完整 Cargo 检查前应移除 `capability_probe.rs`、`capability_preflight.rs`、`capability_infrastructure.rs` 三个生成文件。运行器拒绝覆盖已有同名入口。

## 各轮观察

| 轮次 | 0.144.4 | 0.174.0 | 含义 |
| --- | --- | --- | --- |
| 七项必要 CLI 参数 | 全部存在 | 全部存在 | 帮助只说明参数存在，不证明实际配置或运行安全 |
| 当前生产 model catalog | 缺 `base_instructions`，退出 1 | 缺 `support_verbosity`，退出 1 | 当前 catalog 模板不完整；精确版本允许列表也不能发现此问题 |
| 补齐 catalog | 额外 `multi_agent_v1` | 额外 `multi_agent_v1` 和三个目标工具 | 运行预检能观察默认工具漂移，并按原契约拒绝 |
| 关闭 multi_agent/goals | `update_plan`、`view_image` | 仅 `view_image` | 新版移除旧工具不应等同于新增危险能力 |
| 允许已知工具集合子集 | 正常 JSONL 完成 | 正常 JSONL 完成 | 不需要版本号相等，未知、重复、非 function 工具仍拒绝 |
| 原 positional prompt + 空 stdin | stderr 有固定 stdin 提示 | 同左 | 生产 stderr 全空检查会把正常提示当失败 |
| 显式 `-` + stdin 文本 | stderr 为空 | stderr 为空 | 保留严格 stderr 检查，无需忽略任意 warning |

catalog 研究补充项为 `base_instructions`、`supports_reasoning_summaries`、`supports_reasoning_summary_parameter`、`support_verbosity`、`truncation_policy`、`supports_parallel_tool_calls`、`experimental_supported_tools`；原有纯文本、关闭 shell 和 apply_patch 的字段保留。

运行适配还显式关闭 `features.multi_agent` 和 `features.goals`，并把本次 Provider 的请求/流重试设为 0。参数由同一配置生成，与 CLI 版本字符串无关。

## 最终断言矩阵

| 场景 | 预期 | 0.144.4 | 0.174.0 |
| --- | --- | --- | --- |
| 实际回环预检 | 请求契约、完成事件、退出码、stderr、清理全部成立 | 通过 | 通过 |
| 正常回合经 gateway | CLI 退出 0，完整 agent message，gateway Passed，上游恰好一次 | 通过 | 通过 |
| 上游返回 view_image function call | gateway ToolCallBlocked，CLI 失败 | 拦截 | 拦截 |
| 启用未放行的多代理工具 | gateway RequestRejected，上游 0 次 | 拦截 | 拦截 |
| 非法 sandbox_mode | CLI 在请求前失败，上游 0 次 | 拒绝 | 拒绝 |
| 上游 SSE 缺少完成事件 | gateway UpstreamInvalid，CLI 失败 | 拒绝 | 拒绝 |

每个 gateway 场景都在临时 CODEX_HOME 放置故意损坏的 config.toml，并在临时用户默认 `.codex` 放置哨兵。合法测试能成功，证明本轮 `--ignore-user-config` 生效；前后哨兵和损坏文件字节一致。每次运行后整个 `CodexTempLayout` 清理返回 `Ok(())`。

## 安全边界与仍未证明的事项

- 全程只有本机模拟 Provider、明确假密钥和临时状态；未对真实供应商发起模型请求，不能据此保证 Agent Router/实际模型可用。
- 未验证用户当前安装版本，也没有读取其真实 `.codex` 或 CodexRelay 数据。实验结论绑定下载二进制摘要。
- 本轮没有构建 OS 级网络/文件访问审计；临时 Home、关闭工具、受监控 gateway 与默认目录哨兵证明的是这些已执行场景。Job Object 负责进程生命周期，不是完整文件/网络沙箱。
- 回环成功不能证明任意未来版本都安全；新增安全配置、未知工具/事件、格式变化仍应拒绝并报告具体原因。
- 工具“已知集合子集”只有在所有模型工具响应仍被 gateway 阻断、原有配置隔离和严格 JSONL/stderr 判定保留时才能使用；不允许忽略未知工具、把不完整回合算成功，或使用无限最小版本比较。
- 本轮未验证真实 API 错误、升级/安装、企业 managed requirements 组合或所有模型目录。正式实施应增加这些边界的针对性回归。

## 官方源码依据

- `rust-v0.144.4/codex-rs/protocol/src/openai_models.rs`：ModelInfo 必需字段。
- `rust-v0.174.0/codex-rs/protocol/src/openai_models.rs`：新 ModelInfo 与旧 base_instructions 迁移读取。
- 两版 `codex-rs/features/src/lib.rs`：multi_agent 与 goals 的功能开关。
- `rust-v0.174.0/codex-rs/exec/src/lib.rs`：`StdinPromptBehavior::Forced`（显式 `-`）不会输出额外 stdin 提示。

这些源码来自同 tag 的 `raw.githubusercontent.com/openai/codex`，不是用户本机安装。请求过不存在的旧 features 路径得到 404 后，经官方仓库 tree 定位到 `codex-rs/features/src/lib.rs`。

## 后续实施建议

将版本解析与支持策略分离；保留版本作为诊断。必要参数检测只是第一步，实际预检须同时验证 catalog 加载、关闭额外工具、请求与完成协议；正式运行继续经 gateway。界面显示具体失败阶段与缺失能力，不再统一称“版本不支持”。上线前仍需新任务实施与回归，本轮不放宽生产契约。

## 验证记录

- `npm run test:rust:lib -- codex_`：退出 0，39 项通过，执行 8.76 秒。
- `npm run test:rust:path-safety`：退出 0，3 项通过，执行 0.60 秒。
- 最终 CLI 实验：退出 0；两个独立预检与十个 gateway 场景全部符合预期，详见 `matrix-results.json`。
- Python AST/JSON 解析、研究结果断言与 `git diff --check` 通过；没有正式源码差异。
- 完整 `npm run check` 退出 0：Trellis 8 项、前端/发布控制台 440 项、Rust 466 项通过；1 个既有重型嵌套 check 用例 ignored。类型检查、fmt、Clippy 与依赖图检查通过。
