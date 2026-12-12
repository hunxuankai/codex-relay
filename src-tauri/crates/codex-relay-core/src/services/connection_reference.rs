use super::cli_profile_catalog::CliProfileCatalog;
use super::connection_service::ConnectionService;
use super::connection_state::{ConnectionState, digest};
use super::connection_store::invalid_connection;
use super::transaction_service::coordinated::CoordinatedRequest;
use super::transaction_service::coordinated::read_profile;
use super::transaction_service::{FileChange, FileChanges, TransactionRequest};
use crate::error::AppError;
use crate::infrastructure::file_fingerprint::FileSetFingerprint;
use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::safe_log::redact;
use crate::infrastructure::user_environment::{UserEnvironment, UserValue};
use crate::models::cli_profile::ProfileAuthMode;
use crate::models::connection::*;
use crate::models::transaction::TransactionOperation;
use std::time::{Duration, Instant};
use toml_edit::Item;

#[derive(Clone)]
pub(super) struct RepairBaseline {
    pub token: String,
    pub consumed: bool,
    pub scope: ConnectionReferenceScope,
    pub target: String,
    pub binding: ConnectionBinding,
    pub files: FileSetFingerprint,
    pub observation: String,
    pub status: ConnectionReferenceStatus,
    pub opened: Instant,
    pub environment_observation: String,
}

impl ConnectionService {
    pub fn prepare_reference_repair(
        &self,
        input: PrepareConnectionReferenceRepairInput,
    ) -> Result<ConnectionReferenceRepair, AppError> {
        let state = ConnectionState::load(self.providers.paths())?;
        if state.fingerprints != input.expected_files {
            return Err(conflict());
        }
        let binding = get_binding(&state, input.scope, &input.target)
            .ok_or_else(invalid_connection)?
            .clone();
        let reference = inspect(&state, self.providers.paths(), &*self.environment)
            .into_iter()
            .find(|row| row.scope == input.scope && row.target == input.target)
            .ok_or_else(invalid_connection)?;
        if reference.observation != input.observation {
            return Err(conflict());
        }
        if reference.status == ConnectionReferenceStatus::Unavailable {
            return Err(invalid_connection());
        }
        let environment_observation =
            self.reference_environment_observation(input.scope, &input.target)?;
        if super::connection_state::fingerprints(self.providers.paths())? != state.fingerprints {
            return Err(conflict());
        }
        let repair_token = uuid::Uuid::new_v4().to_string();
        let mut sessions = self
            .providers
            .reference_repairs
            .lock()
            .map_err(|_| expired())?;
        sessions.retain(|_, session| {
            session.opened.elapsed() < Duration::from_secs(300)
                && !(session.scope == input.scope && session.target == input.target)
        });
        if sessions.len() >= 16 {
            sessions.clear();
        }
        sessions.insert(
            repair_token.clone(),
            RepairBaseline {
                token: repair_token.clone(),
                consumed: false,
                scope: input.scope,
                target: input.target,
                binding,
                files: state.fingerprints,
                observation: reference.observation.clone(),
                status: reference.status,
                opened: Instant::now(),
                environment_observation,
            },
        );
        Ok(ConnectionReferenceRepair {
            repair_token,
            can_clear: reference.status == ConnectionReferenceStatus::MissingTarget,
            can_rebind: matches!(
                reference.status,
                ConnectionReferenceStatus::Matched | ConnectionReferenceStatus::Modified
            ),
            reference,
        })
    }

    pub async fn clear_missing_reference(&self, token: &str) -> Result<ConnectionList, AppError> {
        let baseline = self.take_reference_repair(token)?;
        if baseline.status != ConnectionReferenceStatus::MissingTarget {
            return Err(invalid_connection());
        }
        self.verify_reference_baseline(&baseline)?;
        let paths = self.providers.paths();
        // 只写原磁盘偏好，不能把 hydrate 的兼容投影单独落盘。
        let mut preferences = super::provider_preference_service::ProviderPreferenceService::new(
            paths.provider_preferences_file.clone(),
        )
        .load()?;
        match baseline.scope {
            ConnectionReferenceScope::Global => {
                preferences
                    .connections
                    .global_bindings
                    .remove(&baseline.target);
            }
            ConnectionReferenceScope::Cli => {
                preferences
                    .connections
                    .cli_bindings
                    .remove(&baseline.target);
                preferences
                    .connections
                    .model_groups
                    .retain(|_, group| group.profile_name != baseline.target);
            }
        }
        let bytes = super::provider_preference_service::serialize_store(&preferences)?;
        self.providers
            .transaction_service
            .execute_coordinated_with_preflight(
                CoordinatedRequest {
                    files: TransactionRequest {
                        operation: TransactionOperation::UpdateProvider,
                        provider_id: None,
                        expected_files: Some(baseline.files.clone()),
                        changes: FileChanges {
                            config: FileChange::Unchanged,
                            auth: FileChange::Unchanged,
                            providers: FileChange::Unchanged,
                            preferences: FileChange::Write(bytes),
                        },
                    },
                    profiles: Vec::new(),
                    environment: Vec::new(),
                },
                None,
                || self.verify_reference_baseline(&baseline),
                |paths| {
                    let latest = ConnectionState::load(paths)?;
                    if get_binding(&latest, baseline.scope, &baseline.target).is_some() {
                        return Err(conflict());
                    }
                    verify_target_missing(&latest, paths, baseline.scope, &baseline.target)
                },
            )
            .await?;
        self.list()
    }

    pub(super) fn take_reference_repair(&self, token: &str) -> Result<RepairBaseline, AppError> {
        let mut sessions = self
            .providers
            .reference_repairs
            .lock()
            .map_err(|_| expired())?;
        let baseline = sessions.get_mut(token).ok_or_else(expired)?;
        if baseline.consumed || baseline.opened.elapsed() >= Duration::from_secs(300) {
            return Err(expired());
        }
        // 保留已消费身份至过期，锁内预检才能识别排队期间的新准备会话。
        baseline.consumed = true;
        Ok(baseline.clone())
    }

    pub(super) fn verify_reference_baseline(
        &self,
        baseline: &RepairBaseline,
    ) -> Result<(), AppError> {
        if baseline.opened.elapsed() >= Duration::from_secs(300) {
            return Err(expired());
        }
        if !self
            .providers
            .reference_repairs
            .lock()
            .map_err(|_| expired())?
            .contains_key(&baseline.token)
        {
            return Err(expired());
        }
        let state = ConnectionState::load(self.providers.paths())?;
        if state.fingerprints != baseline.files
            || get_binding(&state, baseline.scope, &baseline.target) != Some(&baseline.binding)
        {
            return Err(conflict());
        }
        let row = inspect(&state, self.providers.paths(), &*self.environment)
            .into_iter()
            .find(|row| row.scope == baseline.scope && row.target == baseline.target)
            .ok_or_else(conflict)?;
        if row.status != baseline.status || row.observation != baseline.observation {
            return Err(conflict());
        }
        if self.reference_environment_observation(baseline.scope, &baseline.target)?
            != baseline.environment_observation
            || super::connection_state::fingerprints(self.providers.paths())? != baseline.files
        {
            return Err(conflict());
        }
        Ok(())
    }

    fn reference_environment_observation(
        &self,
        scope: ConnectionReferenceScope,
        target: &str,
    ) -> Result<String, AppError> {
        if scope != ConnectionReferenceScope::Cli
            || read_profile(self.providers.paths(), target)?.is_none()
        {
            return Ok(String::new());
        }
        let catalog = CliProfileCatalog::read(self.providers.paths())?;
        let mut bytes = catalog.fingerprint.to_vec();
        if let Some(variable) = catalog
            .profiles
            .iter()
            .find(|profile| profile.name == target)
            .and_then(|profile| profile.variable.as_deref())
        {
            bytes.extend_from_slice(&self.environment.user_value(variable)?.fingerprint());
            bytes.push(u8::from(self.environment.system_has_value(variable)?));
        }
        Ok(digest(&bytes))
    }
}

pub(super) fn get_binding<'a>(
    state: &'a ConnectionState,
    scope: ConnectionReferenceScope,
    target: &str,
) -> Option<&'a ConnectionBinding> {
    match scope {
        ConnectionReferenceScope::Global => {
            state.preferences.connections.global_bindings.get(target)
        }
        ConnectionReferenceScope::Cli => state.preferences.connections.cli_bindings.get(target),
    }
}

fn verify_target_missing(
    state: &ConnectionState,
    paths: &AppPaths,
    scope: ConnectionReferenceScope,
    target: &str,
) -> Result<(), AppError> {
    let missing = match scope {
        ConnectionReferenceScope::Global => super::config_service::parse_document(&state.config)?
            .get("model_providers")
            .and_then(|providers| providers.get(target))
            .is_none(),
        ConnectionReferenceScope::Cli => read_profile(paths, target)?.is_none(),
    };
    if missing { Ok(()) } else { Err(conflict()) }
}

pub(super) fn conflict() -> AppError {
    AppError::new(
        "EXTERNAL_MODIFICATION_CONFLICT",
        "关联配置已变化，请重新打开并核对后处理。",
        "reference repair baseline conflict",
    )
}
fn expired() -> AppError {
    AppError::new(
        "CONNECTION_REPAIR_EXPIRED",
        "处理会话已失效，请重新打开并核对引用。",
        "reference repair expired",
    )
}

pub(super) fn inspect(
    state: &ConnectionState,
    paths: &AppPaths,
    environment: &dyn UserEnvironment,
) -> Vec<ConnectionReferenceState> {
    let document = super::config_service::parse_document(&state.config).ok();
    let catalog = (!state.preferences.connections.cli_bindings.is_empty())
        .then(|| CliProfileCatalog::read(paths));
    let mut rows = Vec::new();
    for (scope, bindings) in [
        (
            ConnectionReferenceScope::Global,
            &state.preferences.connections.global_bindings,
        ),
        (
            ConnectionReferenceScope::Cli,
            &state.preferences.connections.cli_bindings,
        ),
    ] {
        for (target, binding) in bindings {
            let mut row = ConnectionReferenceState {
                scope,
                target: redact(target),
                connection_id: binding.connection_id.clone(),
                target_name: None,
                status: ConnectionReferenceStatus::Matched,
                reasons: Vec::new(),
                actual_auth_mode: None,
                observation: String::new(),
            };
            let resolved = state.resolve(binding);
            match scope {
                ConnectionReferenceScope::Global => {
                    row.observation = state.fingerprints.config.sha256.clone().unwrap_or_default();
                    let provider = document
                        .as_ref()
                        .and_then(|doc| doc.get("model_providers"))
                        .and_then(|table| table.get(target));
                    match provider {
                        None => problem(
                            &mut row,
                            ConnectionReferenceStatus::MissingTarget,
                            "targetMissing",
                        ),
                        Some(provider) if provider.as_table_like().is_none() => problem(
                            &mut row,
                            ConnectionReferenceStatus::Unavailable,
                            "invalidConfiguration",
                        ),
                        Some(provider) => {
                            row.target_name =
                                provider.get("name").and_then(Item::as_str).map(|name| {
                                    if state.secrets.connection_keys.values().flatten().any(|key| {
                                        !key.api_key.is_empty() && name.contains(&key.api_key)
                                    }) {
                                        "名称含凭据，已隐藏".into()
                                    } else {
                                        redact(name)
                                    }
                                });
                            if let Ok((url, key)) = resolved {
                                if provider.get("base_url").and_then(Item::as_str) != Some(url) {
                                    problem(
                                        &mut row,
                                        ConnectionReferenceStatus::Modified,
                                        "urlChanged",
                                    );
                                }
                                // 全局绑定的凭据由 auth.json 提供；其他认证来源不能
                                // 当作匹配，也不能仅重写 auth.json 后宣称重新关联成功。
                                if !global_auth_supported(provider) {
                                    problem(
                                        &mut row,
                                        ConnectionReferenceStatus::Unavailable,
                                        "unsupportedConfiguration",
                                    );
                                }
                                if super::config_service::current_provider_id(
                                    document.as_ref().unwrap(),
                                )
                                .as_deref()
                                    == Some(target)
                                {
                                    match super::auth_service::AuthService::new(
                                        paths.auth_file.clone(),
                                    )
                                    .read_api_key()
                                    {
                                        Ok(Some(actual)) if actual == key => (),
                                        Ok(_) => problem(
                                            &mut row,
                                            ConnectionReferenceStatus::Modified,
                                            "credentialChanged",
                                        ),
                                        Err(_) => problem(
                                            &mut row,
                                            ConnectionReferenceStatus::Unavailable,
                                            "credentialUnavailable",
                                        ),
                                    }
                                }
                            }
                        }
                    }
                }
                ConnectionReferenceScope::Cli => {
                    match read_profile(paths, target) {
                        Ok(None) => {
                            row.observation = "missing".into();
                            problem(
                                &mut row,
                                ConnectionReferenceStatus::MissingTarget,
                                "targetMissing",
                            );
                        }
                        Err(_) => problem(
                            &mut row,
                            ConnectionReferenceStatus::Unavailable,
                            "targetUnreadable",
                        ),
                        Ok(Some(bytes)) => {
                            row.observation = digest(&bytes);
                            if binding.profile_sha256.as_deref() != Some(&row.observation) {
                                problem(
                                    &mut row,
                                    ConnectionReferenceStatus::Modified,
                                    "fileChanged",
                                );
                            }
                            let profile = catalog
                                .as_ref()
                                .and_then(|result| result.as_ref().ok())
                                .and_then(|catalog| {
                                    catalog
                                        .profiles
                                        .iter()
                                        .find(|profile| profile.name == *target)
                                });
                            if let Some(profile) = profile.filter(|profile| {
                                profile.problem.is_none()
                                    && profile.source_sha256.as_deref()
                                        == Some(row.observation.as_str())
                            }) {
                                row.actual_auth_mode = profile.auth_mode;
                                if binding.auth_mode != profile.auth_mode {
                                    problem(
                                        &mut row,
                                        ConnectionReferenceStatus::Modified,
                                        "authModeChanged",
                                    );
                                }
                                if let Ok((url, key)) = resolved {
                                    if profile
                                        .effective_provider
                                        .as_ref()
                                        .and_then(|provider| provider.get("base_url"))
                                        .and_then(Item::as_str)
                                        != Some(url)
                                    {
                                        problem(
                                            &mut row,
                                            ConnectionReferenceStatus::Modified,
                                            "urlChanged",
                                        );
                                    }
                                    match profile.auth_mode {
                                        Some(ProfileAuthMode::BearerToken)
                                            if profile
                                                .bearer_token
                                                .as_ref()
                                                .is_some_and(|actual| actual.as_str() == key) => {}
                                        Some(ProfileAuthMode::BearerToken) => problem(
                                            &mut row,
                                            ConnectionReferenceStatus::Modified,
                                            "credentialChanged",
                                        ),
                                        Some(ProfileAuthMode::EnvKey) => {
                                            if profile.variable != binding.variable {
                                                problem(
                                                    &mut row,
                                                    ConnectionReferenceStatus::Modified,
                                                    "variableChanged",
                                                );
                                            }
                                            if let Some(variable) = profile.variable.as_deref() {
                                                match (
                                                    environment.system_has_value(variable),
                                                    environment.user_value(variable),
                                                ) {
                                                    (Ok(false), Ok(value))
                                                        if value == UserValue::text(key) => {}
                                                    (Ok(_), Ok(_)) => problem(
                                                        &mut row,
                                                        ConnectionReferenceStatus::Modified,
                                                        "credentialChanged",
                                                    ),
                                                    _ => problem(
                                                        &mut row,
                                                        ConnectionReferenceStatus::Unavailable,
                                                        "credentialUnavailable",
                                                    ),
                                                }
                                                let shared = catalog.as_ref().and_then(|result| result.as_ref().ok()).is_some_and(|catalog| {
                                                    catalog.default_variable.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(variable)) || catalog.profiles.iter().any(|other| other.name != *target && other.variable.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(variable)))
                                                });
                                                if shared
                                                    || !super::profile_auth::is_dedicated_variable(
                                                        target, variable,
                                                    )
                                                {
                                                    problem(
                                                        &mut row,
                                                        ConnectionReferenceStatus::Modified,
                                                        "variableOwnershipChanged",
                                                    );
                                                }
                                            }
                                        }
                                        None => problem(
                                            &mut row,
                                            ConnectionReferenceStatus::Unavailable,
                                            "unsupportedConfiguration",
                                        ),
                                    }
                                }
                            } else {
                                problem(
                                    &mut row,
                                    ConnectionReferenceStatus::Unavailable,
                                    if profile.is_some_and(|profile| profile.problem.is_none()) {
                                        "targetChangedDuringRead"
                                    } else {
                                        "invalidConfiguration"
                                    },
                                );
                            }
                        }
                    }
                }
            }
            if resolved.is_err() {
                problem(
                    &mut row,
                    ConnectionReferenceStatus::Unavailable,
                    "sourceUnavailable",
                );
            }
            if scope == ConnectionReferenceScope::Cli
                && row.status != ConnectionReferenceStatus::Unavailable
            {
                let stable = read_profile(paths, target).ok().map(|value| {
                    value
                        .map(|bytes| digest(&bytes))
                        .unwrap_or_else(|| "missing".into())
                });
                if stable.as_deref() != Some(&row.observation) {
                    problem(
                        &mut row,
                        ConnectionReferenceStatus::Unavailable,
                        "targetChangedDuringRead",
                    );
                }
            }
            rows.push(row);
        }
    }
    rows
}

fn global_auth_supported(provider: &Item) -> bool {
    provider.get("wire_api").and_then(Item::as_str) == Some("responses")
        && [
            "env_key",
            "experimental_bearer_token",
            "auth",
            "gateway_oauth",
            "aws",
            "gcp",
        ]
        .iter()
        .all(|field| provider.get(field).is_none())
        && provider
            .get("requires_openai_auth")
            .is_none_or(|item| item.as_bool() == Some(true))
        && ["http_headers", "env_http_headers"].iter().all(|field| {
            provider.get(field).is_none_or(|item| {
                item.as_table_like().is_some_and(|headers| {
                    headers.iter().all(|(name, _)| {
                        !name.eq_ignore_ascii_case("authorization")
                            && !name.eq_ignore_ascii_case("proxy-authorization")
                    })
                })
            })
        })
}

fn problem(row: &mut ConnectionReferenceState, status: ConnectionReferenceStatus, reason: &str) {
    if row.status != ConnectionReferenceStatus::Unavailable {
        row.status = status;
    }
    row.reasons.push(reason.into());
}
