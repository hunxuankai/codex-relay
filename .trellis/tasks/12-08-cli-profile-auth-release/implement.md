# 发布实施计划与检查点

阶段：本地发布候选验证。用户“发布更新”已授权执行，目标 v0.7.0；六文件版本和说明已同步，请求校验通过。

1. [x] 只读预检 Latest、权限、默认分支、签名 Secret 名称、活动 Run 和 GitHub Actions 状态。
2. [x] 同步六文件 v0.7.0 与最终中文发布说明，并运行请求校验。
3. [x] 安全临时覆盖下执行等价顺序全量门禁和无 updater 签名变量的普通构建，记录实际产物。
4. [ ] 精确提交候选并普通推送核验，派发唯一 release.yml，持续监控原 Run。
5. [ ] 生产服务审计 Draft 与三项资产，独立公钥验签，通过后公开同一 Release。
6. [ ] 验证 Latest/tag/下载/双平台 manifest 与历史清理，记录限制和真实失败。
7. [ ] 提交证据、归档任务、记录会话日志并最终普通推送核验。

## 检查计划

发布候选触发全量。按现有脚本逐步执行：test:trellis、typecheck、主 Vitest 全套（--maxWorkers=1）、发布控制台 typecheck/全套、Rust 依赖图、fmt、workspace 严格 Clippy、workspace 全测试；成功后移除进程签名变量并 npm run build。命令以日志可轮询方式运行，必要检查失败先定位原因再针对性修复，已过且输入未变的范围不重跑。

发布请求校验、Draft 审计与下载/验签是真实发布行为验证，不为版本文字新增镜像实现的测试。沿用指南/工作流的固定门禁与生产 API。

## 实时证据

- 本地 `test:trellis` 退出 0，8 项；主前端 typecheck 退出 0。
- 主 Vitest 顺序完整套件 63 文件 / 348 项通过（含目录配置发现的控制台测试），耗时约 267 秒；继续执行控制台专属入口与 Rust workspace 门禁。
- 第一次发布请求写 GitHubOutput 时忽略目录未创建，脚本输出路径失败；创建本次证据目录后同一请求校验通过，没有触发远端 Run。
- 原始非秘密日志与结构化结果在 `artifacts/cli-auth-release/`（Git 忽略）；临时测试根由 `isolated-paths.json` 记录。

- 两套前端类型、主测试 348 项/控制台 107 项、依赖图、fmt、workspace Clippy 和 Rust 全测试（24 个结果套件，共 509 通过/0 失败/3 忽略）全部退出 0。全量产品输入未变，不因后续记账重复运行。
- 发布调用器链接过程：初次直接选择旧 rlib/不匹配依赖导致 crate 不可用；按实际 fingerprint 解析当前依赖后进入链接，补全 windows native lib 搜索，并排除历史构建生成的无效 msvcrt 测试库目录后成功。此为忽略目录工具构建，不修改产品、依赖或质量门禁，不曾触发远端发布。
- 普通构建已移除进程 updater 签名变量，当前仍在编译，尚未报告构建成功。

- 本地全量门禁和普通构建完成，实际 Release/NSIS 路径、大小、UTC 时间、SHA-256 已记录 validation.md。候选输入仅六文件版本/说明，依赖无升级；产品源码与已验证功能提交一致。进入精确提交、普通推送、唯一 Run 派发。

## 首轮 CI 失败与修复

Run 48058265184 于 2026-12-08T12:22:24Z 以 failure 结束，完整检查失败，Draft 构建 skipped，未产生可发布 Draft。
根因：本机默认 Rust 1.97.1 / Clippy 0.1.97，CI stable 现为 Rust/Clippy 1.100.0，新 `chunks_exact_to_as_chunks` lint 在 `user_environment.rs:29` 被 `-D warnings` 拒绝。
局部等价修改为 `as_chunks::<2>().0.iter()` 并保留所有检查；使用已安装 1.100.0 执行 workspace fmt/Clippy/tests 与普通构建。前端/Trellis 输入未变，保留已通过全量证据，不重复无关检查。修复后用新候选 SHA 重试，不重跑失败提交。
初次日志保存在 `ci-first-failure.log`；首轮本地隔离空目录用非递归 rmdir 已删除且核验不存在。

- Rust 1.100 首轮本地 Clippy 继续发现新诊断：测试中的 0..2 范围循环只索引 Key 列表，改为迭代器；保留同样两把 Key 的回归行为。修改后 workspace 严格 Clippy 退出 0（14.75 秒），正在运行同工具链全测试和构建。第二次远端派发尚未发生。

- Rust 1.100 全测试：509 通过、0 失败、3 忽略，耗时约 495 秒；普通构建目前链接中，未触发第二远端 Run。实际 Rust 1.100.0 (0ef1bc386 2026-11-09) / Clippy 0.1.100，与首轮 CI 对齐。

- 修正候选本地 Rust 1.100 全量及普通构建全部退出 0；最终产物枚举与日志哈希记录 validation.md。两次新建的 Rust100 空临时目录已逐个非递归删除并核验不存在。进入修正提交与唯一新 Run。
