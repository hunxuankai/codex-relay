# CLI Profile 模型展示与命令覆盖

## 目标

在 CLI Profiles 中直接看清每个入口配置的有效默认模型，并能为同一 Profile 生成使用该 Key 其他模型的启动命令，减少手动查看 TOML 和改命令的步骤。

## 已确认事实

- 当前 `list_cli_profiles` 返回 Profile 名称、Provider、主机、认证状态等信息，但没有返回模型字段；Profile 列表因此无法展示默认模型。
- Profile 配置解析已能读取自身或默认配置中的 `model`，并判断模型是否继承，但目前没有把有效模型作为列表字段返回。
- CLI Profile 卡片当前复制 `codex -p <name>`，复制行为不会执行 Codex。
- 官方 Codex CLI 参考将 `--model` / `-m` 与 `--profile` / `-p` 定义为 `codex` 交互命令的全局选项，可在同一命令使用；`-m` 会覆盖配置模型。
- 创建 CLI Profile 时已有可选默认模型输入；模型 ID 有既有后端安全校验。
- Profile 可能关联连接档案中的指定 URL 和 Key。连接 Key 由后端私有存储维护，普通 Profile 列表不返回明文凭据。
- `provider-preferences.json` 当前为 v6；其连接目录按 Profile 记录 `connectionId`、`baseUrlId` 和 `apiKeyId`，多个 Profile 可以引用同一组地址和 Key。
- 2026-12-10 已下线 CLI Profiles 的远程模型发现与模型分组。旧 `modelGroups` 快照只为兼容保留，不展示、不应用。

## 已确认需求

- 每个 CLI Profile 显示当前有效默认模型：优先使用 Profile 文件自己的 `model`，未设置时继承全局 `config.toml` 的 `model`，并标注“继承默认配置”；两处均未设置时显示“未设置”。
- 允许为 Profile 生成带 `-m <model>` 的启动命令，以使用该入口凭据可用的其他模型。
- 模型候选支持手动提供，也支持通过对应 Key 自动获取；手动方式须覆盖不提供模型列表接口的 Key。
- 手动维护及自动获取的模型候选保存在本机，供后续打开 Profile 和复制命令时复用。
- 多个 Profile 使用同一连接档案、地址和 Key 时，共用同一组已保存的模型候选；模型候选以 `(connectionId, baseUrlId, apiKeyId)` 为归属。
- 已关联连接档案的 Profile 可由用户显式触发自动获取；未关联的 Profile 仍可手动维护候选，不自动读取外部 Profile 凭据或访问网络。
- 复制操作仅生成剪贴板命令，不运行 Codex，也不写入 Profile 配置。
- 不向普通前端状态、日志或命令文本暴露 API Key、Token 或环境变量值。
- 保持原有不带 `-m` 的启动命令可用。

## 验收标准

- [x] 每个 CLI Profile 卡片可看到有效默认模型及其来源；无任何模型或配置无效时有清楚状态。
- [x] 用户可选择或手动添加其他模型，并复制包含 `-m` 的正确 Profile 启动命令。
- [x] 已关联 Profile 的自动获取使用该连接档案绑定的地址和 Key；不支持获取或请求失败时，用户仍可手动提供模型。
- [x] 未关联 Profile 可保存并复用手动模型候选，不发起自动网络请求。
- [x] 手动和自动取得的模型候选持久保存；重新打开页面或应用后仍可复用；相同连接、地址和 Key 的 Profile 共用候选。
- [x] 未选择模型时仍能复制原启动命令；所有复制操作都不运行 Codex、不改写配置。
- [x] 模型选择与模型获取过程不把凭据值带入前端、日志、剪贴板或持久化记录。
- [x] 打开 CLI Profiles、刷新列表和启动应用都不发起模型网络请求；只有用户点击获取时才访问对应地址。

## 可观察行为切片与测试边界

1. Profile 列表读取有效模型及继承来源：以前端 `list_cli_profiles` DTO 和 Profile 卡片为公开边界；Rust TOML 解析使用临时 `AppPaths::for_test`，前端视图测试可 mock typed Tauri 返回值，不读真实用户目录。
2. 按所选模型复制命令：以 Profile 卡片操作和 clipboard 为边界；测试断言 `-m`、Profile 参数与模型 ID，验证选择临时覆盖不会写配置或调用 Codex。
3. 手动/自动模型候选共享与持久化：以 typed Tauri 命令和连接目录偏好存取为边界；偏好与密钥解析使用真实临时存储，不 mock Rust 存取；自动请求使用本地 Mock HTTP 服务，断言目标 URL/Key 选择正确及响应/错误不泄密。

## 范围外

- 恢复模型分组、跨 Key 按模型集合归组、批量应用或自动修改 Profile 的默认模型。
- 为未关联 Profile 自动读取 Profile 内 Token、系统环境或 Windows 用户变量以发起模型请求。
- 在复制命令之外执行 Codex 或验证模型实际可用性。

## 说明

- 本文件记录已确认需求、仓库事实和可观察行为；技术设计与实施清单见同目录 `design.md`、`implement.md`。
- 用户已批准本设计，要求在主分支完成开发并生成 Windows 安装包。验证证据见同目录 `implement.md`。
