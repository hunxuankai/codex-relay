# 实施与验证

## 当前阶段
核心实验、完整检查、最终研究入口复跑与临时清理均已完成，进入提交、归档与普通推送。最初估计 20–40 分钟，下载与 Tauri 冷编译增加耗时，已向用户说明。

## 顺序
- [x] 定位现有门禁、加载安全/测试规范、获取官方发行版本及摘要。
- [x] 下载并验证隔离的官方 CLI。
- [x] 创建研究 harness；使用原有安全 runner 执行能力探测和基线正常回合。
- [x] 分析差异，验证最小实验适配后的正常与负向场景。
- [x] 汇总证据与可行性边界，清理临时入口及实验运行状态。
- [x] 运行必要专项、完整 `npm run check` 与差异/秘密检查。
- [ ] 更新规范判断、提交、归档、会话日志、普通推送并验证远端。

## 验证命令
具体参数由研究运行器生成；预期使用共享 `src-tauri/target`，不创建随机 Cargo target。
- `npm run check:rust-dev-env`
- `cargo run --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --example capability_probe -- <临时实验根>`
- `npm run test:rust:lib -- codex_`
- `npm run test:rust:path-safety`
- `npm run check`
- `git diff --check`

## 失败与限制
- 前序会话执行用户安装的 CLI 版本探测被自动审核拒绝，且安装链接指向受保护路径。本任务采用独立官方发行包，不读取或复制该安装。
- 不执行真实供应商请求，不把本机模拟结果提升为供应商兼容结果。

## 本轮检查点
- 实验入口第一次构建因 `pub(in crate::services)` 需要真实 crate 根模块失败；改为直接挂载原有根模块后，`cargo build ... --example capability_probe` 退出 0，用时 8.11 秒。生产源码未改。
- Python 整包下载在数分钟内无有效字节进展，已终止本次下载进程。改用官方更小的 zstd 包、8 个有界 Range 下载，完整重组后仍核对官方 SHA-256，不使用镜像或用户安装。
- `npm run test:rust:lib -- codex_` 退出 0，39 项通过（执行 8.76 秒）；`npm run test:rust:path-safety` 退出 0，3 项通过（执行 0.60 秒）。均使用成对临时 Relay 覆盖。
- 官方 0.144.4/0.174.0 的 zstd 包 SHA-256 校验通过，二进制版本探测退出 0；两版均提供七项必要 CLI 参数，新版被现有版本字符串门禁拒绝。
- 直接复用生产配置，两版在首次请求前分别因 model catalog 缺少 `base_instructions`/`support_verbosity` 失败。补齐官方 ModelInfo 必需字段后均到达回环，但被生产工具门禁拒绝；原版出现 `multi_agent_v1`，新版出现 `multi_agent_v1` 与目标管理工具，且不再暴露 `update_plan`。
- 两版均向 stderr 输出已知 stdin 提示；正式实现要求 stderr 完全为空，故还需精确诊断分类。以上失败证明仅移除版本比较不会使测试可用。
- 统一研究适配已完成两版共 10 项 gateway 断言：正常回合通过，function call、未知工具、非法配置和不完整响应分别阻断。增加单独回环预检和每次启动二进制摘要复核后进行最终复跑。
- stderr 提示通过显式 `-` 和 stdin 文本消除，未忽略 stderr；新版本少一个 `update_plan` 用已知工具子集契约兼容，未知/重复/非 function 工具继续拒绝。
- 临时例程模块挂载与 SHA-256 格式化各发生构建错误，均只涉及研究入口，修正后构建通过；正式代码未变。
- 最终矩阵退出 0：2 个独立预检 + 10 个 gateway 场景满足预期。旧/新版本预检耗时 1238/1695 毫秒，正常回合 1223/1931 毫秒；负向按特定类别拒绝。
- 临时 examples 三个文件已删除，正式源码无差异。最初包含计算路径删除的复合命令被自动审核拒绝；改为经过枚举的三个明确绝对文件路径清理成功，没有残留要求用户处理。
- Python AST、结果 JSON 断言与 `git diff --check` 通过；研究 Rust 已 rustfmt。完整 `npm run check` 正在执行，日志位于忽略的 artifacts 目录。
- 完整检查前半程：Trellis 8 项、前端 59 文件/333 项、发布控制台 17 文件/107 项及两套类型检查通过；Clippy 退出成功，用时 3 分 50 秒。全量 Rust tests 正在编译。

## 最终验证与交付
- `npm run check` 退出 0：Trellis 8 项；前端 333 项；发布控制台 107 项；Rust 466 项，0 失败，1 个既有 ignored（通过生产后端再次运行完整 check 的重型嵌套用例）。Rust Clippy 3 分 50 秒，test 构建 6 分 20 秒。
- 研究入口增加根路径、模式、二进制摘要与预检失败立即停止保护后，最终 `cargo run ... matrix` 退出 0，2 个预检与 10 个 gateway 场景全部通过；最新证据已保存为 `research/matrix-results.json`。
- 独立官方 CLI 下载根、每次运行的临时 Home/SQLite/用户目录、三个临时 example、专用 example 的 exe/pdb/指纹/增量缓存均清理并验证不存在；没有残留实验进程。共享 Cargo 缓存保留。
- 正式 `src`、`src-tauri`、scripts、依赖清单均无差异；只有任务研究材料与相关规范补充。研究 AST/JSON、路径/令牌扫描与 `git diff --check` 通过。
- 后续 Git 收尾只使用已配置的 `origin/main`，工作提交、归档和日志后统一普通推送；最终本地/远端 SHA 核验见当前会话工具输出。
