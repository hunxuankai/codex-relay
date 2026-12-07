# Provider 可用性与 Codex 兼容性测试规范

## Scenario：用户显式测试 Provider

### 1. 范围/触发条件

- 触发条件：用户在 Provider 详情点击“测试 API 可用性”或在确认高级对话框后点击“运行 Codex 兼容性测试”。
- 启动、自检、Provider 列表刷新、文件监控和普通配置写入不得隐式触发模型请求或 Codex 回合。
- 两类测试共用单活动注册表，但结果、超时和错误分类彼此独立；结果只存在本次前端会话。

### 2. 签名

```rust
use tauri::ipc::InvokeError;

pub async fn test_provider_api(
    state: State<'_, AppState>,
    provider_id: String,
    request_id: String,
    use_proxy: bool,
) -> Result<CommandResult<ProviderAvailabilityResult>, InvokeError>;

pub async fn test_provider_codex_compatibility(
    state: State<'_, AppState>,
    provider_id: String,
    request_id: String,
    use_proxy: bool,
) -> Result<CommandResult<ProviderAvailabilityResult>, InvokeError>;

pub fn cancel_provider_test(
    state: State<'_, AppState>,
    request_id: String,
) -> CommandResult<bool>;
```

服务边界为 `ProviderAvailabilityService::test_api(provider_id, request_id, use_proxy)` 和
`ProviderAvailabilityService::test_codex(provider_id, request_id, use_proxy)`。command 只负责 UUID/参数解析、
一次服务调用和 `CommandResult<T>` 映射；密钥不出现在 command 参数或返回值。

### 3. 请求/响应/环境契约

- `ProviderAvailabilityResult` 使用 camelCase，字段包括 `providerId`、`kind`、`status`、`code`、
  `message`、`model`、`durationMs`、`testedAt`、可选 `httpStatus`、`codexVersion`、`codexDiagnostics` 和 `trace`。
- `codexDiagnostics` 只用于 Codex，含 `stage`（environment/cliDetection/capabilities/preflight/provider/cleanup/completed）
  与 `missingCapabilities`（仅来自本地必要参数常量的字符串数组）。API 返回 null，旧结果缺省兼容 null；不得携带原始命令输出。
- `trace` 只用于 API 测试，并与同一次结果一起返回：`request` 包含实际 `method`、最终 URL 和
  JSON body；URL 的 userinfo 与敏感查询值必须先移除。`response` 包含 HTTP `status`、有界文本
  `body` 和 `bodyTruncated`，未收到 HTTP 响应时为 `null`。请求构造前失败和所有 Codex 结果的
  `trace` 均为 `null`。
- API 请求固定发送一次 `/responses`：当前 Provider、当前偏好模型、Bearer 密钥、无 `tools`、
  `stream=false`、最多 16 个输出 token；30 秒超时、256 KiB 响应上限、不跟随重定向、不重试。
- 前端 IPC 使用 camelCase `useProxy: boolean`，Rust command 接收 `use_proxy: bool`。`false` 表示
  默认直连：不读取网络代理设置，API 客户端与 Codex gateway 都保持 `.no_proxy()`；`true` 表示请求
  使用已保存的 Relay 代理。
- 目标解析和测试读取密钥、Provider 偏好与网络代理时使用只读边界。`use_proxy=true` 只能在
  `network_proxy.enabled=true` 且地址非空时取得代理；缺失、禁用或空地址返回稳定错误，绝不静默
  回退直连。缺少 `providers.json` 或 `settings.json` 不得创建、备份或改写应用数据。
- API 探针与 Codex 兼容性 gateway 必须接收同一个已解析代理值；不得继承环境代理，也不得把代理
  地址记录到公开结果、日志或通知。
- Codex 先检查 managed requirements 并创建临时 Home/SQLite/workdir/profile；版本与帮助探测也使用该布局，
  所有成功/失败/取消出口显式清理。版本只解析为最长 64 字节的受限版本格式，不决定是否支持。
- `exec --help` 必须提供 `--json`、`--strict-config`、`--ignore-user-config`、`--ignore-rules`、
  `--ephemeral`、`--sandbox`、`--skip-git-repo-check` 的选项定义；正文提及和长前缀不能算支持。
  帮助检测通过后仍必须实际运行回环预检，不能用最小版本比较代替。
- 请求、纯文本 catalog 与 `-` + stdin 共用统一构造器；catalog 包含已验证必需字段，关闭
  shell/apply_patch、多代理与目标管理能力；本次 Provider 请求和流重试均为 0。
- 子进程覆盖 HOME/USERPROFILE/APPDATA/LOCALAPPDATA/TEMP/TMP、CODEX_HOME/CODEX_SQLITE_HOME 和成对 Relay 路径；
  不继承环境代理/CA 路径或真实密钥。真实密钥仅由 Rust gateway 注入上游 Header。
- Codex 预检和真实请求工具集合允许 `update_plan`、`view_image` 的无重复子集（可为空）；未知、重复、
  非 function 工具均拒绝。任意工具调用/Hook/MCP/plugin/web/权限事件或未知 JSONL 仍不得放行。
- preflight 回环服务器必须区分传输失败与完整请求验证失败：读取阶段的 `Io` 直接关闭该连接并
  继续等待，不得伪装成 HTTP 400；只有已完整解析但方法、端点、认证、模型、形状或工具集合
  不匹配时才返回 400 并 fail closed。
- preflight 通过需要两份独立证据同时成立：服务器得到的请求验证报告，以及 Codex 子进程的
  成功 JSONL 输出。响应写入/半关闭的本机收尾错误不得覆盖已经得到的验证报告；若 Codex 未
  收到完整 SSE，其进程输出验证仍会失败。
- 状态固定为 `passed`、`failed`、`unsupported`、`cancelled`。只有用户显式 API 测试结果可在
  `trace` 中包含实际请求 JSON 和最多 256 KiB 的响应正文；256 KiB 上限必须应用于 UTF-8 损失转换、
  密钥移除和通用凭据清理后的最终公开文本，不只限制网络原始字节。不得包含 Header、API Key、代理地址、
  命令行、环境变量、临时路径或堆栈。若正文意外回显当前真实密钥，必须在 Rust 网络边界移除；
  日志、通知、事件、Debug 和 Codex 结果不得包含 trace 正文。

### 4. 验证与错误矩阵

| 条件 | 状态 | 稳定 code |
|---|---|---|
| Provider、模型或密钥缺失/配置无效 | `failed` | `PROVIDER_TEST_*` |
| `use_proxy=true` 且网络代理未启用或地址为空 | command failure | `PROVIDER_TEST_PROXY_DISABLED` |
| API 401/403/404/429/5xx、DNS/连接/TLS/超时 | `failed` | `API_HTTP_*` / `API_NETWORK_*` / `API_TIMEOUT` |
| 非 JSON、非 Responses、正文超过 256 KiB | `failed`；保留已有有界 trace，超限标记 `bodyTruncated=true` | `API_RESPONSE_INVALID` / `API_RESPONSE_TOO_LARGE` |
| DNS/连接/TLS/超时/取消且未收到 HTTP 响应 | 保留 request trace，`response=null` | 原稳定网络/超时/取消 code |
| 找不到 Codex CLI | `unsupported` | `CODEX_CLI_MISSING` |
| CLI 版本探测/安全格式解析失败 | `unsupported`，stage=cliDetection | `CODEX_VERSION_PROBE_FAILED` |
| 帮助读取失败/缺少必要选项 | `unsupported`，stage=capabilities，保留检测版本 | `CODEX_CAPABILITY_PROBE_FAILED` / `CODEX_CAPABILITIES_MISSING` |
| 回环未知工具/请求不合约/配置启动失败/输出不合约 | `unsupported`，stage=preflight | `CODEX_PREFLIGHT_TOOLS_UNSUPPORTED` / `CODEX_PREFLIGHT_REQUEST_UNSUPPORTED` / `CODEX_PREFLIGHT_CONFIG_REJECTED` / `CODEX_PREFLIGHT_OUTPUT_UNSUPPORTED` |
| managed requirements、临时路径、工具预检或严格配置门禁失败 | `unsupported` | `CODEX_*_UNSUPPORTED` / `CODEX_PREFLIGHT_FAILED` |
| preflight 连接读取发生瞬时 `Io` | 不返回 400；继续等待下一连接，最终仍受原超时约束 |
| preflight 完整请求不符合安全契约 | 返回 400，并映射 `CODEX_PREFLIGHT_FAILED` |
| Codex 工具调用、未知 JSONL、远端协议/退出异常 | `failed` | `CODEX_TOOL_CALL_BLOCKED` / `CODEX_JSONL_INVALID` / `CODEX_PROCESS_FAILED` |
| 超时或进程树无法终止 | `failed` | `CODEX_TIMEOUT` / `CODEX_PROCESS_TREE_FAILED` |
| 用户取消 | `cancelled` | `PROVIDER_TEST_CANCELLED` |
| 临时目录清理未验证成功 | `failed` | `CODEX_CLEANUP_FAILED` |

CLI 缺失、版本探测失败和能力缺失保持不同 code。预检报告等待按 25 毫秒检查取消，并共享预检阶段剩余超时；失败进程只等待 250 毫秒报告收尾，不能再等满一个阶段。

### 5. 良好/基线/错误用例

- 良好：回环 Provider 返回完成的 Responses JSON；API 结果为 `passed`，请求只出现一次，DTO trace
  可展示同次请求/响应，而 Debug 与日志不含正文或密钥。
- 良好：默认 `use_proxy=false` 在没有 `settings.json` 时仍直连成功且文件保持不存在；启用代理后 API
  与 Codex gateway 都使用同一已保存代理。
- 基线：Provider 没有密钥、没有模型偏好或用户取消；不建立外部请求，返回稳定安全结果并释放活动注册项。
- 基线：测试目录中缺少 `providers.json`/`settings.json` 时，测试结束后两文件仍不存在。
- 错误：Codex 预检工具集合漂移、真实 SSE 含 function/custom tool call、stdout/stderr 超限、派生进程未退出或清理失败；
  必须在相应边界 fail closed，不得把部分成功显示为通过。请求已启用但不存在的代理后悄然改走直连同样禁止。

### 6. 必需测试及断言点

- Rust 单元：DTO camelCase 序列化、安全 Debug、目标解析、API 请求构造、URL userinfo/敏感查询清理、
  HTTP 错误正文、无响应、原始与最终 UTF-8 文本的 256 KiB 有界前缀/截断标记、错误分类、单活动取消、
  版本与 CLI 缺失分类。
- Rust 服务/command：`use_proxy=false` 不创建设置且 API/Codex 都不使用代理；`use_proxy=true` 的禁用或空
  代理返回 `PROVIDER_TEST_PROXY_DISABLED`，camelCase `useProxy` 正确映射到 command 参数。
- Rust 回环集成：预检核对 Provider/模型/Bearer 假密钥/工具集合；真实 gateway 只注入目标测试密钥，工具 SSE 到达 Codex 前被阻断。
- Windows 进程专项：Job Object 加入、父子树终止、1 MiB stdout/stderr 上限、超时/取消、清理前路径校验和清理失败。
- preflight 协议单元测试使用内存 `Read + Write`，断言传输 `Io` 不产生 400、完整非法请求仍产生
  400；服务集成测试保留真实 TCP，并分别覆盖正常 gateway 与工具调用阻断。
- `path_safety`：默认 `.codex` 与 `CodexRelay` 哨兵递归快照前后一致；测试只使用 `AppPaths::for_test` 和回环边界。
- Vitest：API/Codex 结果独立、trace 透传与失效、详情弹窗请求/响应/无响应/截断、关闭与焦点恢复、
  确认门禁、取消、禁用原因、aria-label 和窄窗口布局。

### 7. 错误与正确做法

#### 错误

```rust
// 把找不到可执行文件和版本漂移合并，调用方无法给出准确行动建议。
CodexRunnerError::VersionProbeFailed | CodexRunnerError::ExecutableUnavailable
```

#### 正确

```rust
match error {
    CodexRunnerError::ExecutableUnavailable => "CODEX_CLI_MISSING",
    CodexRunnerError::VersionProbeFailed => "CODEX_VERSION_PROBE_FAILED",
    CodexRunnerError::MissingCapabilities(_) => "CODEX_CAPABILITIES_MISSING",
    _ => /* 其他稳定安全分类 */,
}
```

传输层 `Io` 不能改写成协议拒绝：

```rust
match parsed_request {
    Err(CodexPreflightFailure::Io) => Err(CodexPreflightFailure::Io),
    Err(validation_failure) => {
        let _ = write_bad_request(stream);
        Err(validation_failure)
    }
    Ok(report) => {
        let _ = write_preflight_sse(stream);
        Ok(report)
    }
}
```

代理选择必须在 service 统一完成，不能只由 UI 或某一个测试路径决定：

```rust
// 错误：API 与 Codex 对代理模式采用不同默认值，或禁用代理后静默直连。
let api_proxy = settings.network_proxy.enabled.then_some(settings.network_proxy.url);
let gateway = CodexCompatibilityGateway::start(target, None).await?;

// 正确：两个路径使用相同的只读解析结果。
let proxy = self.resolve_test_proxy(use_proxy)?;
provider_http::probe_api(&target, proxy.as_deref(), &self.app_version, &mut active.cancel).await;
let gateway = CodexCompatibilityGateway::start(target, proxy.as_deref()).await?;
```

两类测试都必须先解析目标 Provider 的密钥；但 API 密钥只在后端 HTTP 客户端短暂使用，Codex 密钥只在受监控 gateway 的上游
Header 中使用，任何一层都不得把它放进 argv、临时文件、JSONL、日志或前端普通状态。

API trace 必须来自实际网络边界，不能由前端根据 Provider 配置重建：

```rust
// 错误：只返回错误分类，或让前端重新拼装一个可能与实际请求不一致的详情。
Err(map_http_status(status))

// 正确：错误与同一次请求已形成的有界 trace 一起返回。
Err(ApiProbeFailure::with_trace(map_http_status(status), trace))
```

## 官方 CLI 契约回归

2026-12-07 的实验发现 catalog 不完整、默认工具漂移、工具减少误拒绝与 stdin 普通提示问题。
当前实现已接入统一能力/隔离适配，历史证据保留在
`.trellis/tasks/archive/2026-12/12-07-codex-capability-feasibility/research/findings.md`。

- 默认 fake/纯 JSON 测试不能证明官方 CLI 能加载 catalog。更改适配器时必须用独立官方下载且摘要固定的
  二进制运行 `official_cli_runs_complete_service_contract`；默认套件忽略该用例，绝不发现或运行用户安装。
- 显式设置 `CODEX_RELAY_TEST_CLI`（系统临时目录内、解析链接后仍在其中）和
  `CODEX_RELAY_TEST_CLI_SHA256`；通过 `cargo test ... official_cli_runs_complete_service_contract -- --ignored --nocapture` 执行。
- 官方用例经过生产 SystemCodexRuntime、能力/预检、gateway 和清理链；覆盖正常、工具调用、HTTP 401、
  不完整响应和已观察到请求后的取消，逐次检查临时路径、哨兵、四次进程调用及上游单请求。
- 新版本少一个已知工具可接受；未知/重复工具、配置回退、stderr、未知事件、缺完成信号仍必须失败。
  本轮两个版本通过不表示所有未来版本、真实供应商、系统级网络隔离或安装流程均已验证。
