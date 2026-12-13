use crate::error::AppError;
use crate::infrastructure::file_fingerprint::{FileFingerprint, FileSetFingerprint};
use crate::infrastructure::path_service::AppPaths;
use crate::models::health::{
    HealthCheck, HealthCheckAction, HealthCheckActionKind, HealthLevel, HealthReport,
};
use crate::models::provider::{ProviderApiKeyStatus, ProviderBaseUrlStatus};
use crate::services::autostart_service::AutostartService;
use crate::services::backup_service::BackupService;
use crate::services::config_service;
use crate::services::provider_service::ProviderService;
use crate::services::settings_service::SettingsService;
use chrono::Utc;
use std::fs::{self, OpenOptions};
use std::future::Future;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;
use uuid::Uuid;

const CODEX_PROBE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CodexProbeResult {
    Detected(String),
    Missing,
    TimedOut,
    Failed(String),
}

pub trait CodexCommandProbe: Send + Sync {
    fn probe(
        &self,
        timeout_duration: Duration,
    ) -> Pin<Box<dyn Future<Output = CodexProbeResult> + Send + '_>>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemCodexCommandProbe;

impl CodexCommandProbe for SystemCodexCommandProbe {
    fn probe(
        &self,
        timeout_duration: Duration,
    ) -> Pin<Box<dyn Future<Output = CodexProbeResult> + Send + '_>> {
        Box::pin(async move {
            let mut command = Command::new("codex");
            command.arg("--version");
            run_codex_probe_command(command, timeout_duration).await
        })
    }
}

async fn run_codex_probe_command(
    mut command: Command,
    timeout_duration: Duration,
) -> CodexProbeResult {
    command.kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match timeout(timeout_duration, command.output()).await {
        Err(_) => CodexProbeResult::TimedOut,
        Ok(Err(error)) if error.kind() == ErrorKind::NotFound => CodexProbeResult::Missing,
        Ok(Err(error)) => CodexProbeResult::Failed(error.kind().to_string()),
        Ok(Ok(output)) if output.status.success() => {
            let version = String::from_utf8_lossy(&output.stdout)
                .trim()
                .chars()
                .take(200)
                .collect::<String>();
            CodexProbeResult::Detected(if version.is_empty() {
                "已检测".into()
            } else {
                version
            })
        }
        Ok(Ok(output)) => {
            CodexProbeResult::Failed(format!("exit-code-{}", output.status.code().unwrap_or(-1)))
        }
    }
}

#[derive(Clone)]
pub struct SelfCheckService {
    paths: AppPaths,
    settings_service: SettingsService,
    autostart_service: AutostartService,
    codex_probe: Arc<dyn CodexCommandProbe>,
    backup_service: BackupService,
    app_version: String,
    baseline: Arc<Mutex<Option<FileSetFingerprint>>>,
}

impl SelfCheckService {
    pub fn new(
        paths: AppPaths,
        settings_service: SettingsService,
        autostart_service: AutostartService,
        codex_probe: Arc<dyn CodexCommandProbe>,
        app_version: impl Into<String>,
    ) -> Self {
        let app_version = app_version.into();
        Self {
            backup_service: BackupService::new(paths.backups_dir.clone(), app_version.clone()),
            paths,
            settings_service,
            autostart_service,
            codex_probe,
            app_version,
            baseline: Arc::new(Mutex::new(None)),
        }
    }

    pub fn run_critical_checks(&self) -> HealthReport {
        self.collect_critical_checks(true)
    }

    pub async fn run_extended_checks(&self) -> HealthReport {
        let mut report = self.collect_critical_checks(false);
        self.append_configuration_checks(&mut report.checks);
        self.append_autostart_check(&mut report.checks);
        self.append_transaction_and_backup_checks(&mut report.checks);
        self.append_external_modification_check(&mut report.checks);
        report.checks.push(self.codex_cli_check().await);
        report.level = aggregate_level(&report.checks);
        report.generated_at = Utc::now().to_rfc3339();
        report
    }

    pub fn sync_baseline_for_application_write(
        &self,
        before: Option<&FileSetFingerprint>,
        after: &FileSetFingerprint,
    ) {
        let mut baseline = self
            .baseline
            .lock()
            .expect("self-check baseline lock poisoned");
        let Some(current_baseline) = baseline.as_mut() else {
            *baseline = Some(after.clone());
            return;
        };
        let Some(before) = before else {
            return;
        };
        if file_content_changed(&before.config, &after.config) {
            current_baseline.config = after.config.clone();
        }
        if file_content_changed(&before.auth, &after.auth) {
            current_baseline.auth = after.auth.clone();
        }
        if file_content_changed(&before.providers, &after.providers) {
            current_baseline.providers = after.providers.clone();
        }
        if file_content_changed(&before.preferences, &after.preferences) {
            current_baseline.preferences = after.preferences.clone();
        }
    }

    pub fn sync_baseline_full(&self, current: &FileSetFingerprint) {
        *self
            .baseline
            .lock()
            .expect("self-check baseline lock poisoned") = Some(current.clone());
    }

    pub async fn acknowledge_external_modification(&self) -> Result<HealthReport, AppError> {
        let current = FileSetFingerprint::from_paths(
            &self.paths.config_file,
            &self.paths.auth_file,
            &self.paths.providers_file,
            &self.paths.provider_preferences_file,
        )?;
        self.sync_baseline_full(&current);
        Ok(self.run_extended_checks().await)
    }

    fn collect_critical_checks(&self, record_baseline: bool) -> HealthReport {
        let mut checks = Vec::new();
        match self.settings_service.bootstrap() {
            Ok(_) => checks.push(normal_check(
                "bootstrap",
                "应用目录",
                "应用数据目录和默认文件已就绪。",
            )),
            Err(error) => checks.push(detailed_check(
                "bootstrap",
                "应用目录",
                HealthLevel::Error,
                error.public_message(),
                vec![format!("错误码：{}", error.code())],
                Some("请检查应用数据目录权限或关闭占用进程后重新运行完整自检。"),
                Vec::new(),
            )),
        }
        checks.push(directory_check(
            "codex-home",
            "Codex 配置目录",
            &self.paths.codex_home,
            true,
        ));
        checks.push(directory_check(
            "app-data",
            "Codex Relay 数据目录",
            &self.paths.app_data_dir,
            false,
        ));
        checks.push(directory_check(
            "backup-directory",
            "备份目录",
            &self.paths.backups_dir,
            false,
        ));
        checks.push(directory_check(
            "log-directory",
            "日志目录",
            &self.paths.logs_dir,
            false,
        ));
        checks.push(file_presence_check(
            "config-file",
            "config.toml",
            &self.paths.config_file,
            "config.toml 尚不存在，可通过首次引导新增 Provider。",
            "检测文件：config.toml（尚未创建）",
            "可前往全局配置新增首个 Provider 自动生成，或打开配置目录放入已有配置。",
            vec![open_global_config_action(), open_config_directory_action()],
        ));
        checks.push(file_presence_check(
            "auth-file",
            "auth.json",
            &self.paths.auth_file,
            "auth.json 尚不存在，启用 Provider 时会创建。",
            "检测文件：auth.json（尚未创建）",
            "前往全局配置启用 Provider 或应用 API Key 时会自动创建该文件。",
            vec![open_global_config_action()],
        ));

        let provider_state =
            ProviderService::new(self.paths.clone(), self.app_version.clone()).list_providers();
        let current_provider = match provider_state {
            Ok(state) => {
                checks.push(normal_check(
                    "provider-list",
                    "Provider 列表",
                    &format!("已加载 {} 个 Provider。", state.providers.len()),
                ));
                state.active_provider_id
            }
            Err(error) => {
                checks.push(detailed_check(
                    "provider-list",
                    "Provider 列表",
                    HealthLevel::Error,
                    error.public_message(),
                    vec![format!("错误码：{}", error.code())],
                    Some("请核对受管配置文件格式，必要时前往备份恢复还原最近完好备份。"),
                    vec![open_backups_action(), open_config_directory_action()],
                ));
                None
            }
        };

        if record_baseline
            && let Ok(fingerprint) = FileSetFingerprint::from_paths(
                &self.paths.config_file,
                &self.paths.auth_file,
                &self.paths.providers_file,
                &self.paths.provider_preferences_file,
            )
        {
            let mut baseline = self
                .baseline
                .lock()
                .expect("self-check baseline lock poisoned");
            if baseline.is_none() {
                *baseline = Some(fingerprint);
            }
        }

        HealthReport {
            level: aggregate_level(&checks),
            checks,
            config_directory: self.paths.codex_home.to_string_lossy().into_owned(),
            current_provider,
            generated_at: Utc::now().to_rfc3339(),
        }
    }

    fn append_configuration_checks(&self, checks: &mut Vec<HealthCheck>) {
        let source = match fs::read_to_string(&self.paths.config_file) {
            Ok(source) => source,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                checks.push(detailed_check(
                    "config-parse",
                    "Codex 配置",
                    HealthLevel::Warning,
                    "config.toml 尚不存在。",
                    vec!["检测文件：config.toml（尚未创建）".into()],
                    Some("前往全局配置新增首个 Provider 即可自动创建 config.toml。"),
                    vec![open_global_config_action(), open_config_directory_action()],
                ));
                return;
            }
            Err(_) => {
                checks.push(detailed_check(
                    "config-parse",
                    "Codex 配置",
                    HealthLevel::Error,
                    "无法读取 config.toml。",
                    vec!["检测文件：config.toml（读取失败，可能缺少权限或被其他进程锁定）".into()],
                    Some("请检查文件权限与占用状态后重新自检，或从备份恢复。"),
                    vec![open_config_directory_action(), open_backups_action()],
                ));
                return;
            }
        };
        let document = match config_service::parse_document(&source) {
            Ok(document) => {
                checks.push(normal_check(
                    "config-parse",
                    "Codex 配置",
                    "config.toml 格式有效。",
                ));
                document
            }
            Err(error) => {
                let mut details = vec![
                    "检测文件：config.toml".into(),
                    format!("错误码：{}", error.code()),
                ];
                if let Some(line) = config_service::parse_document_error_line(&source) {
                    details.push(format!("错误位置：第 {line} 行附近存在 TOML 语法错误"));
                }
                checks.push(detailed_check(
                    "config-parse",
                    "Codex 配置",
                    HealthLevel::Error,
                    error.public_message(),
                    details,
                    Some("请在修复 config.toml 语法错误后重新自检，或前往备份恢复还原最近备份。"),
                    vec![open_backups_action(), open_config_directory_action()],
                ));
                return;
            }
        };

        let providers = match config_service::list_provider_configs(&document) {
            Ok(providers) => providers,
            Err(error) => {
                checks.push(detailed_check(
                    "provider-configs",
                    "Provider 配置",
                    HealthLevel::Error,
                    error.public_message(),
                    vec![
                        "检测文件：config.toml（model_providers 表格式异常）".into(),
                        format!("错误码：{}", error.code()),
                    ],
                    Some("请检查 config.toml 中的 model_providers 定义，或从最近备份恢复。"),
                    vec![open_backups_action(), open_config_directory_action()],
                ));
                return;
            }
        };
        let invalid_providers = providers
            .iter()
            .filter_map(|provider| {
                config_service::validate_provider_config(provider)
                    .err()
                    .map(|error| {
                        format!(
                            "Provider {}：{}",
                            sanitize_identifier_for_display(&provider.id),
                            error.public_message()
                        )
                    })
            })
            .collect::<Vec<_>>();
        if invalid_providers.is_empty() {
            checks.push(normal_check(
                "provider-configs",
                "Provider 配置",
                "所有 Provider 的 Name、Base URL 和 Wire API 均有效。",
            ));
        } else {
            const MAX_DETAILS: usize = 10;
            let invalid_count = invalid_providers.len();
            let mut details = invalid_providers
                .into_iter()
                .take(MAX_DETAILS)
                .collect::<Vec<_>>();
            if invalid_count > MAX_DETAILS {
                details.push(format!("其余 {} 项已省略", invalid_count - MAX_DETAILS));
            }
            checks.push(detailed_check(
                "provider-configs",
                "Provider 配置",
                HealthLevel::Error,
                &format!("发现 {invalid_count} 个无效 Provider 配置。"),
                details,
                Some("请前往全局配置修正或移除上述无效 Provider，或手动检查 config.toml。"),
                vec![open_global_config_action(), open_config_directory_action()],
            ));
        }

        let active = config_service::current_provider_id(&document);
        match active.as_deref() {
            Some(active) if providers.iter().any(|provider| provider.id == active) => checks.push(
                normal_check("active-provider", "当前 Provider", "当前 Provider 存在。"),
            ),
            Some(active) => checks.push(detailed_check(
                "active-provider",
                "当前 Provider",
                HealthLevel::Error,
                "顶层 model_provider 不存在于 Provider 列表。",
                vec![
                    format!("顶层 model_provider：{}", sanitize_identifier_for_display(active)),
                    format!("已定义 Provider 数量：{} 个", providers.len()),
                ],
                Some("请前往全局配置切换到一个有效 Provider，或在 config.toml 中修正 model_provider。"),
                vec![open_global_config_action(), open_config_directory_action()],
            )),
            None if providers.is_empty() => checks.push(detailed_check(
                "active-provider",
                "当前 Provider",
                HealthLevel::Warning,
                "尚未配置 Provider。",
                vec!["当前尚未定义任何 Provider".into()],
                Some("请前往全局配置新增首个 Provider。"),
                vec![open_global_config_action()],
            )),
            None => checks.push(detailed_check(
                "active-provider",
                "当前 Provider",
                HealthLevel::Error,
                "config.toml 缺少顶层 model_provider。",
                vec![
                    "检测字段：config.toml 未设置顶层 model_provider".into(),
                    format!("已定义 Provider 数量：{} 个", providers.len()),
                ],
                Some("请前往全局配置启用一个已有 Provider 以补全顶层 model_provider。"),
                vec![open_global_config_action()],
            )),
        }

        let provider_state =
            match ProviderService::new(self.paths.clone(), self.app_version.clone())
                .list_providers()
            {
                Ok(state) => state,
                Err(error) => {
                    checks.push(detailed_check(
                        "provider-managed-state",
                        "Provider 受管状态",
                        HealthLevel::Error,
                        error.public_message(),
                        vec![format!("错误码：{}", error.code())],
                        Some("请核对受管配置与偏好文件完整性，必要时从备份恢复。"),
                        vec![open_backups_action()],
                    ));
                    return;
                }
            };

        if let Some(active) = active {
            let Some(provider) = provider_state
                .providers
                .iter()
                .find(|provider| provider.id == active)
            else {
                return;
            };
            let safe_provider_id = sanitize_identifier_for_display(&provider.id);
            match provider.base_url_status {
                ProviderBaseUrlStatus::Managed => checks.push(normal_check(
                    "managed-base-url",
                    "当前 Base URL",
                    "当前地址已纳入 Relay 管理。",
                )),
                ProviderBaseUrlStatus::External => checks.push(detailed_check(
                    "managed-base-url",
                    "当前 Base URL",
                    HealthLevel::Error,
                    "当前地址尚未命名纳入 Relay 管理。",
                    vec![
                        format!("当前 Provider：{safe_provider_id}"),
                        "状态：config.toml 中的 base_url 未匹配 Relay 已保存的命名地址".into(),
                    ],
                    Some("请前往全局配置将该地址命名保存，或切换为已纳管的命名地址。"),
                    vec![open_global_config_action()],
                )),
            }

            if provider.preference_configured {
                checks.push(normal_check(
                    "provider-model-preference",
                    "Provider 模型偏好",
                    "已配置当前模型与推理强度。",
                ));
            } else {
                checks.push(detailed_check(
                    "provider-model-preference",
                    "Provider 模型偏好",
                    HealthLevel::Error,
                    "当前 Provider 尚未配置模型偏好。",
                    vec![
                        format!("当前 Provider：{safe_provider_id}"),
                        "状态：缺少模型列表、默认模型或推理强度配置".into(),
                    ],
                    Some("请前往全局配置为当前 Provider 选择默认模型与推理强度。"),
                    vec![open_global_config_action()],
                ));
            }

            match provider.api_key_status {
                ProviderApiKeyStatus::Managed => {
                    checks.push(normal_check(
                        "current-provider-key",
                        "当前 Provider API Key",
                        "当前密钥已纳入 Relay 管理。",
                    ));
                    checks.push(normal_check(
                        "auth-json",
                        "Codex 认证",
                        "auth.json 包含已纳管的 OPENAI_API_KEY。",
                    ));
                    checks.push(normal_check(
                        "auth-key-match",
                        "API Key 一致性",
                        "当前认证密钥与命名密钥一致。",
                    ));
                }
                ProviderApiKeyStatus::External => {
                    checks.push(detailed_check(
                        "current-provider-key",
                        "当前 Provider API Key",
                        HealthLevel::Error,
                        "当前认证密钥尚未命名纳入 Relay 管理。",
                        vec![
                            format!("当前 Provider：{safe_provider_id}"),
                            "状态：auth.json 中的认证密钥未匹配已保存的命名密钥".into(),
                        ],
                        Some("请前往全局配置导入当前认证密钥为命名密钥，或切换为已有命名密钥。"),
                        vec![open_global_config_action()],
                    ));
                    checks.push(normal_check(
                        "auth-json",
                        "Codex 认证",
                        "auth.json 包含 OPENAI_API_KEY。",
                    ));
                    checks.push(detailed_check(
                        "auth-key-match",
                        "API Key 一致性",
                        HealthLevel::Error,
                        "当前认证密钥与已保存命名密钥不一致。",
                        vec![
                            format!("当前 Provider：{safe_provider_id}"),
                            "状态：auth.json 当前认证密钥与该 Provider 已保存命名密钥不匹配".into(),
                        ],
                        Some("请前往全局配置导入当前密钥，或重新应用目标命名密钥。"),
                        vec![open_global_config_action()],
                    ));
                }
                ProviderApiKeyStatus::Missing => {
                    checks.push(detailed_check(
                        "current-provider-key",
                        "当前 Provider API Key",
                        HealthLevel::Error,
                        "当前 Provider 尚未设置 API Key。",
                        vec![
                            format!("当前 Provider：{safe_provider_id}"),
                            "状态：未在 auth.json 与命名密钥库中找到可用密钥".into(),
                        ],
                        Some("请前往全局配置为当前 Provider 添加并应用 API Key。"),
                        vec![open_global_config_action()],
                    ));
                    checks.push(detailed_check(
                        "auth-json",
                        "Codex 认证",
                        HealthLevel::Error,
                        "auth.json 缺少 OPENAI_API_KEY。",
                        vec![
                            format!("当前 Provider：{safe_provider_id}"),
                            "检测文件：auth.json 缺少有效的 OPENAI_API_KEY".into(),
                        ],
                        Some("请前往全局配置应用 API Key，软件会自动写入 auth.json。"),
                        vec![open_global_config_action()],
                    ));
                    checks.push(detailed_check(
                        "auth-key-match",
                        "API Key 一致性",
                        HealthLevel::Error,
                        "当前认证密钥缺失。",
                        vec![
                            format!("当前 Provider：{safe_provider_id}"),
                            "状态：auth.json 尚未包含有效认证密钥，无法校验一致性".into(),
                        ],
                        Some("请前往全局配置为当前 Provider 设置并应用 API Key。"),
                        vec![open_global_config_action()],
                    ));
                }
            }
        }
    }

    fn append_autostart_check(&self, checks: &mut Vec<HealthCheck>) {
        let settings = match self.settings_service.load_or_create() {
            Ok(settings) => settings,
            Err(error) => {
                checks.push(detailed_check(
                    "autostart",
                    "开机启动",
                    HealthLevel::Error,
                    error.public_message(),
                    vec![format!("错误码：{}", error.code())],
                    Some("请前往设置与更新检查软件配置状态。"),
                    vec![open_settings_action()],
                ));
                return;
            }
        };
        match self.autostart_service.inspect(settings.autostart_enabled) {
            Ok(state) if state.is_consistent => checks.push(normal_check(
                "autostart",
                "开机启动",
                if state.actual_enabled {
                    "已启用，设置与 Windows 实际状态一致。"
                } else {
                    "未启用，设置与 Windows 实际状态一致。"
                },
            )),
            Ok(state) => checks.push(detailed_check(
                "autostart",
                "开机启动",
                HealthLevel::Warning,
                "软件设置与 Windows 实际开机启动状态不一致。",
                vec![
                    format!(
                        "软件设置：{}",
                        if settings.autostart_enabled {
                            "已启用"
                        } else {
                            "未启用"
                        }
                    ),
                    format!(
                        "Windows 实际状态：{}",
                        if state.actual_enabled {
                            "已启用"
                        } else {
                            "未启用"
                        }
                    ),
                ],
                Some("请前往设置与更新重新切换一次「开机自动启动」以同步状态。"),
                vec![open_settings_action()],
            )),
            Err(error) => checks.push(detailed_check(
                "autostart",
                "开机启动",
                HealthLevel::Warning,
                error.public_message(),
                vec![format!("错误码：{}", error.code())],
                Some("请前往设置与更新重新检查开机启动设置。"),
                vec![open_settings_action()],
            )),
        }
    }

    fn append_transaction_and_backup_checks(&self, checks: &mut Vec<HealthCheck>) {
        if self.paths.app_data_dir.join("transaction.json").exists() {
            checks.push(detailed_check(
                "transaction-marker",
                "配置事务",
                HealthLevel::Error,
                "检测到失败或未完成的配置写入事务。",
                vec!["检测文件：transaction.json（上次配置写入未正常结束或回滚未完全验证）".into()],
                Some("请先前往备份恢复核对并还原最近完好备份，避免在未确认状态下继续覆盖配置。"),
                vec![open_backups_action()],
            ));
        } else {
            checks.push(normal_check(
                "transaction-marker",
                "配置事务",
                "没有未完成的配置事务。",
            ));
        }

        match self.backup_service.list_backups() {
            Ok(inventory) if inventory.backups.len() <= 20 => checks.push(normal_check(
                "backup-count",
                "配置备份",
                &format!("当前有 {} 份事务备份。", inventory.backups.len()),
            )),
            Ok(inventory) => checks.push(detailed_check(
                "backup-count",
                "配置备份",
                HealthLevel::Warning,
                &format!(
                    "当前有 {} 份备份，超过建议上限 20。",
                    inventory.backups.len()
                ),
                vec![format!(
                    "当前备份数量：{} 份（建议上限：20 份）",
                    inventory.backups.len()
                )],
                Some("可前往备份恢复查看历史备份并按需整理旧备份。"),
                vec![open_backups_action()],
            )),
            Err(error) => checks.push(detailed_check(
                "backup-count",
                "配置备份",
                HealthLevel::Error,
                error.public_message(),
                vec![format!("错误码：{}", error.code())],
                Some("请检查备份目录权限并前往备份恢复核对备份状态。"),
                vec![open_backups_action()],
            )),
        }
    }

    fn append_external_modification_check(&self, checks: &mut Vec<HealthCheck>) {
        let baseline = self
            .baseline
            .lock()
            .expect("self-check baseline lock poisoned")
            .clone();
        let Some(baseline) = baseline else {
            return;
        };
        match FileSetFingerprint::from_paths(
            &self.paths.config_file,
            &self.paths.auth_file,
            &self.paths.providers_file,
            &self.paths.provider_preferences_file,
        ) {
            Ok(current) => {
                let diffs = collect_external_modification_diffs(&baseline, &current);
                if diffs.is_empty() {
                    checks.push(normal_check(
                        "external-modification",
                        "外部修改",
                        "关键自检后配置文件未发生外部变化。",
                    ));
                } else {
                    checks.push(detailed_check(
                        "external-modification",
                        "外部修改",
                        HealthLevel::Warning,
                        &format!("检测到 {} 个受管配置文件在基线后发生了变化。", diffs.len()),
                        diffs,
                        Some("请确认上述变更是否由你本人或其他工具引起；核对无误后点击「确认并更新基线」即可消除警告，若非预期可从备份恢复。"),
                        vec![
                            acknowledge_external_modification_action(),
                            open_config_directory_action(),
                            open_backups_action(),
                        ],
                    ));
                }
            }
            Err(error) => checks.push(detailed_check(
                "external-modification",
                "外部修改",
                HealthLevel::Warning,
                error.public_message(),
                vec![format!("错误码：{}", error.code())],
                Some("请检查受管配置文件权限后重新运行完整自检。"),
                vec![open_config_directory_action()],
            )),
        }
    }

    async fn codex_cli_check(&self) -> HealthCheck {
        match self.codex_probe.probe(CODEX_PROBE_TIMEOUT).await {
            CodexProbeResult::Detected(version) => {
                normal_check("codex-cli", "Codex CLI", &format!("已检测：{version}"))
            }
            CodexProbeResult::Missing => detailed_check(
                "codex-cli",
                "Codex CLI",
                HealthLevel::Warning,
                "未检测到 Codex CLI，但 Provider 配置管理功能仍可使用。",
                vec!["探测结果：未在当前系统 PATH 中找到 codex 可执行文件".into()],
                Some(
                    "如需使用 Codex CLI 或兼容性测试，请安装 Codex CLI 并确认已加入 PATH；仅管理配置可忽略此警告。",
                ),
                Vec::new(),
            ),
            CodexProbeResult::TimedOut => detailed_check(
                "codex-cli",
                "Codex CLI",
                HealthLevel::Warning,
                "执行 codex --version 超时，但 Provider 配置管理功能仍可使用。",
                vec!["探测结果：执行 codex --version 超过 3 秒超时上限".into()],
                Some("请检查本机 Codex CLI 是否响应缓慢或被安全软件拦截；仅管理配置可忽略此警告。"),
                Vec::new(),
            ),
            CodexProbeResult::Failed(reason) => detailed_check(
                "codex-cli",
                "Codex CLI",
                HealthLevel::Warning,
                "Codex CLI 检测失败，但 Provider 配置管理功能仍可使用。",
                vec![format!(
                    "探测结果：{}",
                    sanitize_identifier_for_display(&reason)
                )],
                Some("请在终端运行 codex --version 排查环境问题；仅管理配置可忽略此警告。"),
                Vec::new(),
            ),
        }
    }
}

fn directory_check(id: &str, label: &str, path: &Path, is_codex_home: bool) -> HealthCheck {
    let actions = if is_codex_home {
        vec![open_config_directory_action()]
    } else {
        Vec::new()
    };
    if !path.is_dir() || fs::read_dir(path).is_err() {
        return detailed_check(
            id,
            label,
            HealthLevel::Error,
            "目录不存在或不可读。",
            vec!["原因：目标目录不存在或当前账户缺少读取权限".into()],
            Some("请确认目录存在且当前 Windows 账户具备读写权限后重新自检。"),
            actions,
        );
    }
    let probe = path.join(format!(".codex-relay-write-probe-{}", Uuid::new_v4()));
    let writable = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&probe)
        .and_then(|mut file| file.write_all(b"probe"))
        .is_ok();
    let _ = fs::remove_file(&probe);
    if writable {
        normal_check(id, label, "目录可读写。")
    } else {
        detailed_check(
            id,
            label,
            HealthLevel::Error,
            "目录不可写。",
            vec!["原因：无法在目录内创建临时写探针文件".into()],
            Some("请检查目录写入权限及安全软件受控文件夹拦截设置。"),
            actions,
        )
    }
}

fn file_presence_check(
    id: &str,
    label: &str,
    path: &Path,
    missing_message: &str,
    detail: &str,
    suggestion: &str,
    actions: Vec<HealthCheckAction>,
) -> HealthCheck {
    if path.is_file() {
        normal_check(id, label, "文件存在。")
    } else {
        detailed_check(
            id,
            label,
            HealthLevel::Warning,
            missing_message,
            vec![detail.into()],
            Some(suggestion),
            actions,
        )
    }
}

fn file_content_changed(before: &FileFingerprint, after: &FileFingerprint) -> bool {
    before.exists != after.exists || before.sha256 != after.sha256
}

fn file_content_diff(
    label: &str,
    before: &FileFingerprint,
    after: &FileFingerprint,
) -> Option<String> {
    match (before.exists, after.exists) {
        (false, true) => Some(format!("{label}：文件已新增")),
        (true, false) => Some(format!("{label}：文件已移除")),
        (true, true) if before.sha256 != after.sha256 => Some(format!("{label}：内容已变更")),
        _ => None,
    }
}

fn collect_external_modification_diffs(
    baseline: &FileSetFingerprint,
    current: &FileSetFingerprint,
) -> Vec<String> {
    [
        file_content_diff("config.toml", &baseline.config, &current.config),
        file_content_diff("auth.json", &baseline.auth, &current.auth),
        file_content_diff("providers.json", &baseline.providers, &current.providers),
        file_content_diff(
            "provider-preferences.json",
            &baseline.preferences,
            &current.preferences,
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn sanitize_identifier_for_display(raw: &str) -> String {
    const MAX_CHARS: usize = 64;
    let cleaned = raw
        .trim()
        .chars()
        .filter(|ch| !ch.is_control())
        .collect::<String>();
    if cleaned.is_empty() {
        return "<未命名>".into();
    }
    let mut chars = cleaned.chars();
    let truncated = chars.by_ref().take(MAX_CHARS).collect::<String>();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

fn open_global_config_action() -> HealthCheckAction {
    HealthCheckAction {
        kind: HealthCheckActionKind::OpenGlobalConfig,
        label: "前往全局配置".into(),
    }
}

fn open_backups_action() -> HealthCheckAction {
    HealthCheckAction {
        kind: HealthCheckActionKind::OpenBackups,
        label: "前往备份恢复".into(),
    }
}

fn open_settings_action() -> HealthCheckAction {
    HealthCheckAction {
        kind: HealthCheckActionKind::OpenSettings,
        label: "前往设置与更新".into(),
    }
}

fn open_config_directory_action() -> HealthCheckAction {
    HealthCheckAction {
        kind: HealthCheckActionKind::OpenConfigDirectory,
        label: "打开配置目录".into(),
    }
}

fn acknowledge_external_modification_action() -> HealthCheckAction {
    HealthCheckAction {
        kind: HealthCheckActionKind::AcknowledgeExternalModification,
        label: "确认并更新基线".into(),
    }
}

fn normal_check(id: &str, label: &str, message: &str) -> HealthCheck {
    HealthCheck {
        id: id.into(),
        label: label.into(),
        level: HealthLevel::Normal,
        message: message.into(),
        details: Vec::new(),
        suggestion: None,
        actions: Vec::new(),
    }
}

fn detailed_check(
    id: &str,
    label: &str,
    level: HealthLevel,
    message: &str,
    details: Vec<String>,
    suggestion: Option<&str>,
    actions: Vec<HealthCheckAction>,
) -> HealthCheck {
    HealthCheck {
        id: id.into(),
        label: label.into(),
        level,
        message: message.into(),
        details,
        suggestion: suggestion.map(str::to_owned),
        actions,
    }
}

fn aggregate_level(checks: &[HealthCheck]) -> HealthLevel {
    if checks.iter().any(|check| check.level == HealthLevel::Error) {
        HealthLevel::Error
    } else if checks
        .iter()
        .any(|check| check.level == HealthLevel::Warning)
    {
        HealthLevel::Warning
    } else {
        HealthLevel::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use crate::infrastructure::path_service::AppPaths;
    use crate::services::autostart_service::{AutostartBackend, AutostartService};
    use crate::services::settings_service::SettingsService;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[cfg(windows)]
    #[test]
    #[ignore = "仅由无控制台回归测试启动的隔离子进程调用"]
    fn console_probe_child() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> *mut std::ffi::c_void;
        }
        assert_eq!(
            std::env::var("CODEX_RELAY_CONSOLE_PROBE_CHILD").as_deref(),
            Ok("1")
        );
        // 直接查询窗口句柄；无窗口控制台仍可能允许打开 CONOUT$。
        let console_attached = !unsafe { GetConsoleWindow() }.is_null();
        println!("probe-console-attached={console_attached}");
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn system_probe_runs_without_a_windows_console_window() {
        let directory = tempfile::tempdir().unwrap();
        if std::env::var_os("CODEX_RELAY_CONSOLE_PROBE_HOST").is_none() {
            // 模拟正式 GUI 没有父控制台的启动环境，避免继承测试终端掩盖闪窗。
            let mut host = Command::new(std::env::current_exe().unwrap());
            host.args([
                "--exact",
                "services::self_check_service::tests::system_probe_runs_without_a_windows_console_window",
                "--nocapture",
            ])
            .env("CODEX_RELAY_CONSOLE_PROBE_HOST", "1")
            .current_dir(directory.path())
            .kill_on_drop(true)
            .creation_flags(0x0000_0008); // DETACHED_PROCESS，仅测试宿主。
            let output = timeout(Duration::from_secs(15), host.output())
                .await
                .unwrap()
                .unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--ignored",
                "--exact",
                "services::self_check_service::tests::console_probe_child",
                "--nocapture",
                "--quiet",
            ])
            .env("CODEX_RELAY_CONSOLE_PROBE_CHILD", "1")
            .current_dir(directory.path());

        let result = run_codex_probe_command(command, Duration::from_secs(10)).await;

        assert!(
            matches!(&result, CodexProbeResult::Detected(version) if version.contains("probe-console-attached=false")),
            "expected a successful probe with no console, got {result:?}"
        );
    }

    #[derive(Default)]
    struct FakeAutostartBackend {
        enabled: Mutex<bool>,
    }

    impl AutostartBackend for FakeAutostartBackend {
        fn is_enabled(&self) -> Result<bool, AppError> {
            Ok(*self.enabled.lock().unwrap())
        }

        fn enable(&self) -> Result<(), AppError> {
            *self.enabled.lock().unwrap() = true;
            Ok(())
        }

        fn disable(&self) -> Result<(), AppError> {
            *self.enabled.lock().unwrap() = false;
            Ok(())
        }
    }

    struct FakeCodexProbe {
        result: CodexProbeResult,
        calls: AtomicUsize,
    }

    impl FakeCodexProbe {
        fn new(result: CodexProbeResult) -> Self {
            Self {
                result,
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl CodexCommandProbe for FakeCodexProbe {
        fn probe(
            &self,
            _timeout: std::time::Duration,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = CodexProbeResult> + Send + '_>>
        {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let result = self.result.clone();
            Box::pin(async move { result })
        }
    }

    fn create_paths(directory: &tempfile::TempDir) -> AppPaths {
        AppPaths::for_test(
            directory.path().join("codex"),
            directory.path().join("app-data"),
        )
        .unwrap()
    }

    fn valid_service(
        probe: Arc<FakeCodexProbe>,
        autostart_enabled: bool,
    ) -> (tempfile::TempDir, AppPaths, SelfCheckService) {
        let directory = tempfile::tempdir().unwrap();
        let paths = create_paths(&directory);
        let settings_service = SettingsService::new(paths.clone());
        let mut settings = settings_service.bootstrap().unwrap();
        settings.autostart_enabled = autostart_enabled;
        settings_service.save(&settings).unwrap();
        fs::write(
            &paths.config_file,
            include_str!("../../../fixtures/config-multiple-providers.toml"),
        )
        .unwrap();
        fs::write(
            &paths.auth_file,
            include_str!("../../../fixtures/auth-api-key.json"),
        )
        .unwrap();
        fs::write(
            &paths.providers_file,
            include_str!("../../../fixtures/providers-multiple.json"),
        )
        .unwrap();
        fs::write(
            &paths.provider_preferences_file,
            include_str!("../../../fixtures/provider-preferences-multiple.json"),
        )
        .unwrap();
        let backend = Arc::new(FakeAutostartBackend::default());
        *backend.enabled.lock().unwrap() = autostart_enabled;
        let service = SelfCheckService::new(
            paths.clone(),
            settings_service,
            AutostartService::new(backend),
            probe,
            "0.1.0",
        );
        (directory, paths, service)
    }

    fn legacy_override_service(
        probe: Arc<FakeCodexProbe>,
    ) -> (tempfile::TempDir, AppPaths, SelfCheckService) {
        let (directory, paths, service) = valid_service(probe, false);
        let config = include_str!("../../../fixtures/config-multiple-providers.toml").replacen(
            "base_url = \"https://provider-a.example.com/v1\"",
            "base_url = \"https://provider-b.example.com/v1\"",
            1,
        );
        fs::write(&paths.config_file, config).unwrap();
        fs::write(
            &paths.auth_file,
            "{\n  \"OPENAI_API_KEY\": \"test-key-b-not-real\"\n}\n",
        )
        .unwrap();
        fs::write(
            &paths.provider_preferences_file,
            r#"{
  "version": 4,
  "providers": {
    "provider-a": {
      "baseUrls": [{
        "id": "legacy-default",
        "name": "默认地址",
        "url": "https://provider-a.example.com/v1"
      }],
      "modelPreference": {
        "models": ["gpt-5.6-sol"],
        "selectedModel": "gpt-5.6-sol",
        "reasoningEfforts": { "gpt-5.6-sol": "medium" },
        "fastEnabled": false
      }
    },
    "provider-b": {
      "baseUrls": [{
        "id": "legacy-default",
        "name": "默认地址",
        "url": "https://provider-b.example.com/v1"
      }],
      "modelPreference": {
        "models": ["gpt-5.5"],
        "selectedModel": "gpt-5.5",
        "reasoningEfforts": { "gpt-5.5": "medium" },
        "fastEnabled": false
      }
    }
  },
  "connectionOverride": {
    "targetProviderId": "provider-a",
    "sourceProviderId": "provider-b",
    "appliedBaseUrlId": "legacy-default",
    "appliedApiKeyId": "legacy-default",
    "restoreBaseUrlId": "legacy-default",
    "restoreApiKeyId": "legacy-default"
  }
}"#,
        )
        .unwrap();
        (directory, paths, service)
    }

    #[test]
    fn critical_checks_are_local_and_never_invoke_codex_command() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, _paths, service) = valid_service(probe.clone(), false);

        let report = service.run_critical_checks();

        assert_eq!(report.level, HealthLevel::Normal);
        assert_eq!(probe.calls.load(Ordering::SeqCst), 0);
        assert!(report.checks.iter().any(|check| check.id == "codex-home"));
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.id == "provider-list")
        );
    }

    #[test]
    fn critical_checks_accept_v2_preferences_without_rewriting_them() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, paths, service) = valid_service(probe, false);
        let legacy = include_bytes!("../../../fixtures/provider-preferences-v2.json");
        fs::write(&paths.provider_preferences_file, legacy).unwrap();

        let report = service.run_critical_checks();

        assert_eq!(report.level, HealthLevel::Normal);
        assert_eq!(fs::read(&paths.provider_preferences_file).unwrap(), legacy);
    }

    #[tokio::test]
    async fn valid_extended_check_reports_cli_and_consistent_autostart_as_normal() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, _paths, service) = valid_service(probe, false);
        service.run_critical_checks();

        let report = service.run_extended_checks().await;

        assert_eq!(report.level, HealthLevel::Normal);
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.id == "codex-cli" && check.level == HealthLevel::Normal)
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.id == "autostart" && check.level == HealthLevel::Normal)
        );
    }

    #[tokio::test]
    async fn extended_self_check_treats_unmatched_legacy_values_as_unmanaged_without_writing() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, paths, service) = legacy_override_service(probe);
        let original = [
            fs::read(&paths.config_file).unwrap(),
            fs::read(&paths.auth_file).unwrap(),
            fs::read(&paths.providers_file).unwrap(),
            fs::read(&paths.provider_preferences_file).unwrap(),
        ];

        let report = service.run_extended_checks().await;
        let json = serde_json::to_string(&report).unwrap();

        assert_eq!(report.level, HealthLevel::Error);
        assert!(
            report.checks.iter().any(|check| {
                check.id == "managed-base-url" && check.level == HealthLevel::Error
            })
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| { check.id == "auth-key-match" && check.level == HealthLevel::Error })
        );
        assert!(
            !report
                .checks
                .iter()
                .any(|check| check.id == "provider-connection-override")
        );
        assert!(!json.contains("test-key-b-not-real"));
        assert_eq!(
            [
                fs::read(&paths.config_file).unwrap(),
                fs::read(&paths.auth_file).unwrap(),
                fs::read(&paths.providers_file).unwrap(),
                fs::read(&paths.provider_preferences_file).unwrap(),
            ],
            original
        );
    }

    #[tokio::test]
    async fn extended_check_reports_unmanaged_active_base_url_as_error() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, paths, service) = valid_service(probe, false);
        fs::write(
            &paths.provider_preferences_file,
            r#"{
  "version": 2,
  "providers": {
    "provider-a": {
      "baseUrls": [
        {
          "id": "65c7650d-d20d-4dca-b445-8aa47fcbe92c",
          "name": "其他地址",
          "url": "https://provider-a-other.example.com/v1"
        }
      ],
      "modelPreference": {
        "models": ["gpt-5.6-sol"],
        "selectedModel": "gpt-5.6-sol",
        "reasoningEfforts": { "gpt-5.6-sol": "medium" }
      }
    }
  }
}
"#,
        )
        .unwrap();

        let report = service.run_extended_checks().await;

        assert_eq!(report.level, HealthLevel::Error);
        assert!(
            report.checks.iter().any(|check| {
                check.id == "managed-base-url" && check.level == HealthLevel::Error
            })
        );
    }

    #[tokio::test]
    async fn missing_or_timed_out_cli_is_only_a_warning() {
        for probe_result in [CodexProbeResult::Missing, CodexProbeResult::TimedOut] {
            let probe = Arc::new(FakeCodexProbe::new(probe_result));
            let (_directory, _paths, service) = valid_service(probe, false);

            let report = service.run_extended_checks().await;

            assert_eq!(report.level, HealthLevel::Warning);
            assert!(
                report
                    .checks
                    .iter()
                    .any(|check| check.id == "codex-cli" && check.level == HealthLevel::Warning)
            );
        }
    }

    #[tokio::test]
    async fn invalid_toml_and_key_mismatch_are_errors_without_secret_leaks() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, paths, service) = valid_service(probe, false);
        fs::write(
            &paths.auth_file,
            "{\n  \"OPENAI_API_KEY\": \"test-key-b-not-real\"\n}\n",
        )
        .unwrap();

        let mismatch = service.run_extended_checks().await;
        let mismatch_json = serde_json::to_string(&mismatch).unwrap();
        assert_eq!(mismatch.level, HealthLevel::Error);
        assert!(!mismatch_json.contains("test-key-a-not-real"));
        assert!(!mismatch_json.contains("test-key-b-not-real"));

        fs::write(&paths.config_file, "model_provider = \"unterminated\n").unwrap();
        let invalid = service.run_extended_checks().await;
        assert_eq!(invalid.level, HealthLevel::Error);
        assert!(
            invalid
                .checks
                .iter()
                .any(|check| check.id == "config-parse" && check.level == HealthLevel::Error)
        );
    }

    #[tokio::test]
    async fn autostart_mismatch_and_transaction_marker_are_reported() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, paths, _service) = valid_service(probe, true);
        fs::write(
            paths.app_data_dir.join("transaction.json"),
            "{\"id\":\"unfinished\"}\n",
        )
        .unwrap();
        // Rebuild service with actual autostart disabled while settings request enabled.
        let settings_service = SettingsService::new(paths.clone());
        let mismatched = SelfCheckService::new(
            paths,
            settings_service,
            AutostartService::new(Arc::new(FakeAutostartBackend::default())),
            Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
                "codex-cli 1.0.0".into(),
            ))),
            "0.1.0",
        );

        let report = mismatched.run_extended_checks().await;

        assert_eq!(report.level, HealthLevel::Error);
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.id == "autostart" && check.level == HealthLevel::Warning)
        );
        assert!(report.checks.iter().any(|check| {
            check.id == "transaction-marker" && check.level == HealthLevel::Error
        }));
    }

    #[tokio::test]
    async fn external_modification_reports_per_file_changes_ignores_mtime_only_and_supports_delta_sync_and_acknowledge()
     {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Detected(
            "codex-cli 1.0.0".into(),
        )));
        let (_directory, paths, service) = valid_service(probe, false);
        service.run_critical_checks();

        // Identical bytes rewritten (mtime may differ) should not trigger external modification.
        let original_config = fs::read_to_string(&paths.config_file).unwrap();
        fs::write(&paths.config_file, &original_config).unwrap();
        let unchanged = service.run_extended_checks().await;
        let unchanged_check = unchanged
            .checks
            .iter()
            .find(|check| check.id == "external-modification")
            .unwrap();
        assert_eq!(unchanged_check.level, HealthLevel::Normal);
        assert!(unchanged_check.details.is_empty());

        // External edit to config.toml and removal of auth.json.
        fs::write(
            &paths.config_file,
            format!("{original_config}\n# external edit\n"),
        )
        .unwrap();
        fs::remove_file(&paths.auth_file).unwrap();

        // Repeated run_critical_checks() must NOT overwrite the existing baseline.
        service.run_critical_checks();

        let drifted = service.run_extended_checks().await;
        let drifted_json = serde_json::to_string(&drifted).unwrap();
        let drifted_check = drifted
            .checks
            .iter()
            .find(|check| check.id == "external-modification")
            .unwrap();
        assert_eq!(drifted_check.level, HealthLevel::Warning);
        assert!(
            drifted_check
                .details
                .iter()
                .any(|item| item == "config.toml：内容已变更")
        );
        assert!(
            drifted_check
                .details
                .iter()
                .any(|item| item == "auth.json：文件已移除")
        );
        assert!(drifted_check.suggestion.is_some());
        assert!(
            drifted_check
                .actions
                .iter()
                .any(|action| action.kind == HealthCheckActionKind::AcknowledgeExternalModification)
        );
        assert!(!drifted_json.contains("test-key-a-not-real"));
        assert!(!drifted_json.contains("# external edit"));

        // An application write touching only provider-preferences.json syncs preferences
        // without masking the unacknowledged external edits on config.toml and auth.json.
        let before_app_write = FileSetFingerprint::from_paths(
            &paths.config_file,
            &paths.auth_file,
            &paths.providers_file,
            &paths.provider_preferences_file,
        )
        .unwrap();
        let prefs = fs::read_to_string(&paths.provider_preferences_file).unwrap();
        fs::write(&paths.provider_preferences_file, format!("{prefs}\n")).unwrap();
        let after_app_write = FileSetFingerprint::from_paths(
            &paths.config_file,
            &paths.auth_file,
            &paths.providers_file,
            &paths.provider_preferences_file,
        )
        .unwrap();
        service.sync_baseline_for_application_write(Some(&before_app_write), &after_app_write);

        let after_delta = service.run_extended_checks().await;
        let after_delta_check = after_delta
            .checks
            .iter()
            .find(|check| check.id == "external-modification")
            .unwrap();
        assert_eq!(after_delta_check.level, HealthLevel::Warning);
        assert!(
            after_delta_check
                .details
                .iter()
                .any(|item| item == "config.toml：内容已变更")
        );
        assert!(
            after_delta_check
                .details
                .iter()
                .any(|item| item == "auth.json：文件已移除")
        );
        assert!(
            !after_delta_check
                .details
                .iter()
                .any(|item| item.contains("provider-preferences.json"))
        );

        // User explicitly acknowledges current configuration as the new baseline.
        let acknowledged = service.acknowledge_external_modification().await.unwrap();
        let ack_check = acknowledged
            .checks
            .iter()
            .find(|check| check.id == "external-modification")
            .unwrap();
        assert_eq!(ack_check.level, HealthLevel::Normal);
        assert!(ack_check.details.is_empty());
        assert!(ack_check.actions.is_empty());
    }

    #[tokio::test]
    async fn abnormal_checks_emit_safe_details_suggestions_and_actions_without_leaking_secrets() {
        let probe = Arc::new(FakeCodexProbe::new(CodexProbeResult::Failed(
            "exit-code-2".into(),
        )));
        let (_directory, paths, _service) = valid_service(probe, true);
        fs::write(
            paths.app_data_dir.join("transaction.json"),
            "{\"id\":\"unfinished\"}\n",
        )
        .unwrap();
        let broken_provider_config = include_str!(
            "../../../fixtures/config-multiple-providers.toml"
        )
        .replacen("wire_api = \"responses\"", "wire_api = \"chat\"", 1);
        fs::write(&paths.config_file, broken_provider_config).unwrap();

        let settings_service = SettingsService::new(paths.clone());
        let service = SelfCheckService::new(
            paths.clone(),
            settings_service,
            AutostartService::new(Arc::new(FakeAutostartBackend::default())),
            Arc::new(FakeCodexProbe::new(CodexProbeResult::Failed(
                "exit-code-2".into(),
            ))),
            "0.1.0",
        );

        let report = service.run_extended_checks().await;
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("test-key-a-not-real"));
        assert!(!json.contains("test-key-b-not-real"));

        let provider_configs = report
            .checks
            .iter()
            .find(|check| check.id == "provider-configs")
            .unwrap();
        assert_eq!(provider_configs.level, HealthLevel::Error);
        assert!(
            provider_configs
                .details
                .iter()
                .any(|item| item.contains("provider-a") && item.contains("responses"))
        );
        assert!(
            provider_configs
                .actions
                .iter()
                .any(|action| action.kind == HealthCheckActionKind::OpenGlobalConfig)
        );

        let autostart = report
            .checks
            .iter()
            .find(|check| check.id == "autostart")
            .unwrap();
        assert!(
            autostart
                .details
                .iter()
                .any(|item| item.contains("软件设置：已启用"))
        );
        assert!(
            autostart
                .details
                .iter()
                .any(|item| item.contains("Windows 实际状态：未启用"))
        );
        assert!(
            autostart
                .actions
                .iter()
                .any(|action| action.kind == HealthCheckActionKind::OpenSettings)
        );

        let tx = report
            .checks
            .iter()
            .find(|check| check.id == "transaction-marker")
            .unwrap();
        assert!(
            tx.details
                .iter()
                .any(|item| item.contains("transaction.json"))
        );
        assert!(
            tx.actions
                .iter()
                .any(|action| action.kind == HealthCheckActionKind::OpenBackups)
        );

        let cli = report
            .checks
            .iter()
            .find(|check| check.id == "codex-cli")
            .unwrap();
        assert!(cli.details.iter().any(|item| item.contains("exit-code-2")));

        // Invalid TOML containing a fake secret on line 2 must report line 2 without echoing the line.
        fs::write(
            &paths.config_file,
            "model_provider = \"provider-a\"\nsecret_token = \"test-key-secret-line-not-real\n",
        )
        .unwrap();
        let invalid = service.run_extended_checks().await;
        let invalid_json = serde_json::to_string(&invalid).unwrap();
        assert!(!invalid_json.contains("test-key-secret-line-not-real"));
        let config_parse = invalid
            .checks
            .iter()
            .find(|check| check.id == "config-parse")
            .unwrap();
        assert_eq!(config_parse.level, HealthLevel::Error);
        assert!(
            config_parse
                .details
                .iter()
                .any(|item| item.contains("第 2 行"))
        );
        assert!(
            config_parse
                .actions
                .iter()
                .any(|action| action.kind == HealthCheckActionKind::OpenBackups)
        );
    }
}
