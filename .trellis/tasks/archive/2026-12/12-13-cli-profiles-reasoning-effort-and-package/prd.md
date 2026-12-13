# 需求文档：CLI Profiles 显示与更改当前等级并打包

## 1. 背景与目标

当前 CLI Profiles 页面每个 Profile 卡片与模型对话框仅展示当前模型（`model`），未展示对应的推理等级（`model_reasoning_effort`），也无法在界面中直接更改当前 Profile 的推理等级。用户希望：

1. 在 CLI Profiles 中除了显示当前模型以外，还在当前模型后以括号显示当前等级（如 `当前模型：gpt-6.3-astra (high)`）。
2. 支持直接更改当前 Profile 的推理等级（包括设置为具体等级，以及在 Profile 自身已覆盖等级时恢复继承全局默认配置）。
3. 完成改动与验证后，执行本地 Windows Release + NSIS 打包并核对产物元数据。

## 2. 功能需求

- **等级读取与投影**：
  - 按 Codex CLI 分层语义读取 `model_reasoning_effort`：目标 `<name>.config.toml` 顶层优先（`profile`），否则继承全局 `config.toml` 顶层（`default`），均缺失时为 `unset`。
  - 若值非字符串、为空、触发脱敏器或包含已知 Token / 用户环境变量密钥，则标记为 `unavailable`，绝不向前端回传原文。
  - 若当前有效模型命中内置模型目录（`model_catalog()`），返回该模型支持的推理等级集合；否则返回完整安全 Codex 推理等级集合（`none / minimal / low / medium / high / xhigh / max / ultra`）。
- **界面显示**：
  - CLI Profile 卡片元数据栏在当前模型后以括号显示当前等级，例如 `当前模型：gpt-6.3-astra (high)`；未设置时显示 `(未设置)`，不可安全显示时提示 `(等级无法安全显示)`。
  - 当等级继承自全局默认配置时，保留清晰的「等级继承默认配置」标识；当模型未设置但等级已设置时，仍可见当前等级。
  - 「模型命令」对话框顶部的当前默认模型区域同样在模型后括号显示当前等级。
- **更改当前等级**：
  - 在 CLI Profile 卡片操作栏提供紧凑的等级选择器（`ElSelect`），支持单次点击更改当前 Profile 的 `model_reasoning_effort`；当该 Profile 自身已独立设置等级时，提供「恢复继承默认」选项以移除 Profile 文件中的 `model_reasoning_effort`。
  - 在「模型命令」对话框中同步提供推理等级分段切换控件（`ElSegmented`）与「继承默认」操作，与卡片选择器共用同一后端事务与刷新流。
  - 写入必须经 `TransactionService::execute_coordinated_with_preflight` 完成：校验四文件指纹、`toml_edit` 局部修改并保留未知字段/注释/认证配置、动态 `profiles.json` 备份、未漂移绑定同步 `profile_sha256`（已外部漂移时不伪造匹配）、写后业务验证与自动回滚。
- **搜索与状态一致**：
  - 筛选框支持按当前等级关键词匹配。
  - 更改成功立即刷新 CLI Profiles 列表与连接状态，并展示明确成功反馈；busy 或扫描报错时禁用更改入口，冲突或失败展示安全中文错误。
- **打包交付**：
  - 按发布/打包门禁完成全量检查后，执行 `npm run build` 生成 Release 主程序与 NSIS 安装包，并记录实际文件路径、大小、最后写入时间与 SHA-256。

## 3. 验收标准

1. `CliProfile` DTO 与前后端测试完整覆盖 `profile` / `default` / `unset` / `unavailable` 四种来源、目录模型与自定义模型的选项投影，以及凭据防泄漏。
2. `apply_cli_profile_reasoning_effort` 通过 coordinated transaction 局部修改/移除顶层 `model_reasoning_effort`，保留注释/未知字段/认证，正确同步未漂移绑定的 `profile_sha256`、保留已漂移绑定指纹、保留旧 Provider Key 投影、支持备份恢复，并拒绝非法 Profile 名、非法等级、损坏 TOML、指纹冲突与不安全路径。
3. CLI Profiles 卡片与模型对话框均在当前模型后括号显示当前等级，且支持更改等级与恢复继承默认；busy/错误禁用与无障碍标签完整。
4. 同步更新 `.trellis/spec/project/connection-cli-profiles.md`。
5. 通过全量 `npm run check` 并成功完成 `npm run build`，枚举 `CodexRelay.exe` 与 NSIS 安装包真实产物元数据。
