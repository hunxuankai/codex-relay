# 支持 GPT-6.3 Astra 模型

## 目标

让 Codex Relay 用户可以在 Provider 模型选择中使用 OpenAI 最新发布的 GPT-6.3 Astra，并保存该模型对应的推理强度与 Fast 偏好。

## 已确认事实

- OpenAI 官方模型目录将其模型 ID 列为 `gpt-6.3-astra`。
- 官方模型说明支持 `low`、`medium`、`high`、`xhigh`、`max` 五档推理强度，默认从 `low` 开始；支持 Fast，不支持 Ultra。
- Provider 可选模型、推理强度校验、Fast 能力与偏好加载由 core 模型目录统一管理，并投影到前端。

## 需求与约束

- 在 Provider 模型目录中新增 `gpt-6.3-astra`，不改变已有模型的选项和兼容行为。
- 用户可以将该模型添加到 Provider、选择任一官方支持的推理强度、启用 Fast，并将选择投影到当前 Codex 配置。
- `ultra`、`none` 等不受支持的推理强度须沿用现有严格拒绝行为。
- 偏好文件结构不变，不接触真实用户凭据或用户目录。
- 生成本次改动对应的 Release 主程序和 Windows x64 NSIS 安装包，并核对实际产物身份。

## 验收标准

- [x] 模型目录显示 `gpt-6.3-astra`，其强度恰为 `low / medium / high / xhigh / max`，默认 `low`，并支持 Fast。
- [x] 独立 Provider 工作流覆盖模型选择、全部有效强度、Fast 设置与当前配置投影。
- [x] 不支持的强度仍被拒绝，现有模型能力和偏好加载行为保持不变。
- [x] 受影响的 Rust 测试、格式检查、相关前端类型检查及差异检查通过。
- [x] Release 主程序与 Windows x64 NSIS 安装包成功生成，并记录实际路径、大小和 SHA-256。

## 范围外

- 不自动更改用户当前所选模型或已有 Provider 配置。
- 不迁移模型偏好文件、不添加新配置字段、不新增模型 API 调用。
