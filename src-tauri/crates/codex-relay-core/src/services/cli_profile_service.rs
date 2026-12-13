use crate::error::AppError;
use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::safe_log::redact;
use crate::infrastructure::user_environment::{
    UserEnvironment, UserValue, desktop_environment, open_environment_settings,
};
use crate::models::cli_profile::{
    ApplyProfileProviderKeyInput, CliProfile, CliProfileList, KeyRestriction, ProfileAuthMode,
    ProfileKeyEdit, ProfileKeySaved, ProfileKeyStatus, ProfileModelSource, ReorderCliProfilesInput,
    SaveProfileKeyInput, VariablePresence,
};
use crate::models::provider::ProviderApiKeySummary;
use crate::services::cli_profile_catalog::{CliProfileCatalog, ProfileConfig};
use crate::services::provider_preference_service::{
    ProviderPreferenceService, ProviderPreferenceStore, serialize_store as serialize_preferences,
    valid_cli_profile_group_id,
};
use crate::services::provider_secret_service::{
    NamedApiKey, ProviderSecretService, ProviderSecretStore,
};
use crate::services::transaction_service::{TransactionService, profile_key_conflict};
use sha2::{Digest, Sha256};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;
use zeroize::Zeroizing;

const EDIT_TTL: Duration = Duration::from_secs(300);

pub struct CliProfileService {
    paths: AppPaths,
    environment: Arc<dyn UserEnvironment>,
    transactions: TransactionService,
    pending_edit: Mutex<Option<EditBaseline>>,
}

struct EditBaseline {
    auth_mode: ProfileAuthMode,
    source_auth_mode: ProfileAuthMode,
    source_variable: Option<(String, [u8; 32])>,
    requires_profile_write: bool,
    files: crate::infrastructure::file_fingerprint::FileSetFingerprint,
    token: String,
    profile_name: String,
    provider_id: String,
    variable: String,
    opened: Instant,
    catalog_fingerprint: [u8; 32],
    variable_fingerprint: [u8; 32],
    provider_key_fingerprints: BTreeMap<String, [u8; 32]>,
}

impl CliProfileService {
    pub(super) fn new(transactions: TransactionService) -> Self {
        let environment = desktop_environment(transactions.paths());
        Self::with_environment(transactions, environment)
    }

    pub fn open_settings(&self) -> Result<(), AppError> {
        open_environment_settings()
    }

    pub fn resolve_profile_file(&self, profile_name: &str) -> Result<std::path::PathBuf, AppError> {
        if !super::cli_profile_catalog::valid_profile_name(profile_name) {
            return Err(AppError::new(
                "INVALID_CLI_PROFILE_NAME",
                "Profile 名称无效。",
                "invalid cli profile name for open",
            ));
        }
        for ancestor in self.paths.codex_home.ancestors() {
            match std::fs::symlink_metadata(ancestor) {
                Ok(metadata)
                    if !metadata.is_dir() || super::cli_profile_catalog::is_link(&metadata) =>
                {
                    return Err(unsafe_profile_open_path());
                }
                Ok(_) => (),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                Err(_) => return Err(unsafe_profile_open_path()),
            }
        }
        let root = match std::fs::symlink_metadata(&self.paths.codex_home) {
            Ok(metadata)
                if metadata.is_dir() && !super::cli_profile_catalog::is_link(&metadata) =>
            {
                std::fs::canonicalize(&self.paths.codex_home)
                    .map_err(|_| unsafe_profile_open_path())?
            }
            Ok(_) => return Err(unsafe_profile_open_path()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(profile_file_not_found());
            }
            Err(_) => return Err(unsafe_profile_open_path()),
        };
        let file_name = format!("{profile_name}.config.toml");
        let candidate = self.paths.codex_home.join(&file_name);
        match std::fs::symlink_metadata(&candidate) {
            Ok(metadata)
                if metadata.is_file() && !super::cli_profile_catalog::is_link(&metadata) => {}
            Ok(_) => return Err(unsafe_profile_open_path()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(profile_file_not_found());
            }
            Err(_) => return Err(unsafe_profile_open_path()),
        }
        let resolved = std::fs::canonicalize(&candidate).map_err(|_| unsafe_profile_open_path())?;
        if resolved.parent() != Some(root.as_path()) || !resolved.is_file() {
            return Err(unsafe_profile_open_path());
        }
        if resolved.file_name().and_then(|name| name.to_str()) != Some(file_name.as_str()) {
            return Err(profile_file_not_found());
        }
        Ok(resolved)
    }

    fn with_environment(
        transactions: TransactionService,
        environment: Arc<dyn UserEnvironment>,
    ) -> Self {
        Self {
            paths: transactions.paths().clone(),
            environment,
            transactions,
            pending_edit: Mutex::new(None),
        }
    }

    pub fn prepare_key_edit(&self, profile_name: &str) -> Result<ProfileKeyEdit, AppError> {
        self.prepare_key_edit_for_mode(profile_name, None)
    }

    pub fn prepare_key_edit_for_mode(
        &self,
        profile_name: &str,
        mode: Option<ProfileAuthMode>,
    ) -> Result<ProfileKeyEdit, AppError> {
        self.check_unbound(profile_name)?;
        let catalog = CliProfileCatalog::read(&self.paths)?;
        let profile = catalog
            .profiles
            .iter()
            .find(|item| item.name == profile_name)
            .filter(|item| item.problem.is_none())
            .ok_or_else(key_read_only)?;
        let current_auth_mode = profile.auth_mode.ok_or_else(key_read_only)?;
        let auth_mode = mode.unwrap_or(current_auth_mode);
        let provider_id = profile.provider_id.clone().ok_or_else(key_read_only)?;
        let source_variable = profile.variable.as_deref();
        let source_value = source_variable.and_then(|name| self.environment.user_value(name).ok());
        let current_key = match current_auth_mode {
            ProfileAuthMode::BearerToken => profile.bearer_token.clone(),
            ProfileAuthMode::EnvKey => source_variable
                .filter(|name| self.environment.system_has_value(name).ok() == Some(false))
                .and_then(|_| source_value.as_ref().and_then(UserValue::secret_text)),
        }
        .filter(|key| valid_profile_key(key));
        let isolates_variable = auth_mode == ProfileAuthMode::EnvKey
            && (current_auth_mode != ProfileAuthMode::EnvKey
                || profile.auth_inherited
                || source_variable.is_some_and(|variable| {
                    !shared_references(&catalog, profile, variable).is_empty()
                }));
        let variable = if auth_mode == ProfileAuthMode::EnvKey {
            if isolates_variable {
                super::profile_auth::available_variable(
                    &catalog,
                    &*self.environment,
                    profile_name,
                    current_key.as_ref().map(|key| key.as_str()),
                )?
            } else {
                source_variable.ok_or_else(key_read_only)?.to_owned()
            }
        } else {
            String::new()
        };
        let current = if auth_mode == ProfileAuthMode::EnvKey {
            let current = self.environment.user_value(&variable);
            if key_restriction(
                &*self.environment,
                &variable,
                &shared_references(&catalog, profile, &variable),
                &current,
            )
            .is_some()
            {
                return Err(key_read_only());
            }
            current?
        } else {
            UserValue::Missing
        };
        let mut provider_key_fingerprints = BTreeMap::new();
        let provider_keys = if profile.provider_defined_in_base {
            self.read_provider_keys(&provider_id)
                .unwrap_or_default()
                .into_iter()
                .filter(|entry| valid_profile_key(&entry.api_key))
                .map(|entry| {
                    provider_key_fingerprints
                        .insert(entry.id.clone(), provider_key_fingerprint(&entry));
                    ProviderApiKeySummary {
                        id: entry.id,
                        name: entry.name,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        let edit = ProfileKeyEdit {
            auth_mode,
            current_auth_mode,
            can_keep_current_key: current_key.is_some(),
            creates_local_provider: super::profile_auth::needs_local_provider(profile, auth_mode),
            isolates_variable,
            profile_name: profile_name.to_owned(),
            provider_id,
            host: profile.host.clone(),
            variable: variable.clone(),
            token: Uuid::new_v4().to_string(),
            replaces_value: if current_auth_mode == ProfileAuthMode::BearerToken {
                profile
                    .bearer_token
                    .as_ref()
                    .is_some_and(|key| !key.is_empty())
            } else {
                source_value
                    .as_ref()
                    .is_some_and(|value| *value != UserValue::Missing)
            },
            relay_process_has_value: auth_mode == ProfileAuthMode::EnvKey
                && self
                    .environment
                    .process_has_value(&variable)
                    .unwrap_or(false),
            provider_keys,
        };
        *self.pending_edit.lock().map_err(|_| expired_edit())? = Some(EditBaseline {
            auth_mode,
            source_auth_mode: current_auth_mode,
            source_variable: source_variable
                .zip(source_value)
                .map(|(name, value)| (name.to_owned(), value.fingerprint())),
            requires_profile_write: auth_mode != current_auth_mode
                || auth_mode == ProfileAuthMode::BearerToken
                || isolates_variable
                || profile.shadowed_token,
            files: crate::services::connection_state::fingerprints(&self.paths)?,
            token: edit.token.clone(),
            profile_name: edit.profile_name.clone(),
            provider_id: edit.provider_id.clone(),
            variable,
            opened: Instant::now(),
            catalog_fingerprint: catalog.fingerprint,
            variable_fingerprint: current.fingerprint(),
            provider_key_fingerprints,
        });
        Ok(edit)
    }

    fn check_unbound(&self, profile_name: &str) -> Result<(), AppError> {
        if ProviderPreferenceService::new(self.paths.provider_preferences_file.clone())
            .load()?
            .connections
            .cli_bindings
            .contains_key(profile_name)
        {
            return Err(AppError::new(
                "PROFILE_CONNECTION_MANAGED",
                "此 Profile 已关联连接档案，请在档案中管理 Key 或重新选择关联。",
                "bound profile cannot bypass connection store",
            ));
        }
        Ok(())
    }

    pub async fn keep_current_key(
        &self,
        profile_name: &str,
        token: &str,
    ) -> Result<ProfileKeySaved, AppError> {
        let baseline = self.take_edit(profile_name, token)?;
        let catalog = CliProfileCatalog::read(&self.paths)?;
        if catalog.fingerprint != baseline.catalog_fingerprint {
            return Err(profile_key_conflict());
        }
        let key = match baseline.source_auth_mode {
            ProfileAuthMode::BearerToken => catalog
                .profiles
                .iter()
                .find(|profile| profile.name == profile_name)
                .and_then(|profile| profile.bearer_token.clone()),
            ProfileAuthMode::EnvKey => {
                if let Some((variable, fingerprint)) = &baseline.source_variable {
                    let value = self.environment.user_value(variable)?;
                    if value.fingerprint() != *fingerprint
                        || self.environment.system_has_value(variable)?
                    {
                        return Err(profile_key_conflict());
                    }
                    value.secret_text()
                } else {
                    None
                }
            }
        }
        .filter(|key| valid_profile_key(key))
        .ok_or_else(|| {
            AppError::new(
                "PROFILE_CURRENT_KEY_UNAVAILABLE",
                "无法确定当前 Key，请输入或选择一把 Key。",
                "current profile key unavailable",
            )
        })?;
        self.write_key(&baseline, key, || Ok(())).await
    }

    fn read_provider_secret_store(&self) -> Result<ProviderSecretStore, AppError> {
        ProviderSecretService::new(self.paths.providers_file.clone()).load_read_only()
    }

    fn read_provider_keys(&self, provider_id: &str) -> Result<Vec<NamedApiKey>, AppError> {
        let mut store = self.read_provider_secret_store()?;
        Ok(store
            .providers
            .remove(provider_id)
            .map(|secret| secret.api_keys)
            .unwrap_or_default())
    }

    pub async fn save_key(&self, input: SaveProfileKeyInput) -> Result<ProfileKeySaved, AppError> {
        let key = Zeroizing::new(input.new_key);
        let baseline = self.take_edit(&input.profile_name, &input.token)?;
        if !valid_profile_key(&key) {
            return Err(AppError::new(
                "INVALID_PROFILE_KEY",
                "Key 不能为空、包含控制字符或首尾空白，且不能超过 4096 字节。",
                "profile key input rejected",
            ));
        }
        self.write_key(&baseline, key, || Ok(())).await
    }

    pub async fn apply_provider_key(
        &self,
        input: ApplyProfileProviderKeyInput,
    ) -> Result<ProfileKeySaved, AppError> {
        let baseline = self.take_edit(&input.profile_name, &input.token)?;
        let expected = baseline
            .provider_key_fingerprints
            .get(&input.api_key_id)
            .ok_or_else(provider_key_unavailable)?;
        let read_key = || {
            self.read_provider_keys(&baseline.provider_id)
                .map_err(|_| provider_key_unavailable())?
                .into_iter()
                .find(|entry| {
                    entry.id == input.api_key_id && provider_key_fingerprint(entry) == *expected
                })
                .map(|entry| Zeroizing::new(entry.api_key))
                .ok_or_else(provider_key_unavailable)
        };
        let key = read_key()?;
        self.write_key(&baseline, key, || read_key().map(|_| ()))
            .await
    }

    fn take_edit(&self, profile_name: &str, token: &str) -> Result<EditBaseline, AppError> {
        let mut pending = self.pending_edit.lock().map_err(|_| expired_edit())?;
        if !pending.as_ref().is_some_and(|edit| {
            edit.token == token
                && edit.profile_name == profile_name
                && edit.opened.elapsed() < EDIT_TTL
        }) {
            return Err(expired_edit());
        }
        pending.take().ok_or_else(expired_edit)
    }

    async fn write_key(
        &self,
        baseline: &EditBaseline,
        key: Zeroizing<String>,
        confirm_source: impl Fn() -> Result<(), AppError> + Send + Sync,
    ) -> Result<ProfileKeySaved, AppError> {
        if baseline.requires_profile_write {
            return self
                .write_profile_authentication(baseline, &key, confirm_source)
                .await;
        }
        let replacement = UserValue::text(&key);
        self.transactions
            .write_profile_environment(
                &*self.environment,
                &baseline.variable,
                baseline.variable_fingerprint,
                &replacement,
                || {
                    if CliProfileCatalog::read(&self.paths)?.fingerprint
                        != baseline.catalog_fingerprint
                        || self.environment.system_has_value(&baseline.variable)?
                    {
                        return Err(profile_key_conflict());
                    }
                    self.check_unbound(&baseline.profile_name)?;
                    confirm_source()
                },
            )
            .await?;
        let environment = Arc::clone(&self.environment);
        let windows_notified = tokio::task::spawn_blocking(move || environment.notify_changed())
            .await
            .unwrap_or(false);
        Ok(ProfileKeySaved {
            auth_mode: baseline.auth_mode,
            windows_notified,
        })
    }

    async fn write_profile_authentication(
        &self,
        baseline: &EditBaseline,
        key: &str,
        confirm_source: impl Fn() -> Result<(), AppError> + Send + Sync,
    ) -> Result<ProfileKeySaved, AppError> {
        use crate::services::transaction_service::coordinated::{
            CoordinatedRequest, ProfileFileChange, read_profile,
        };
        use crate::services::transaction_service::{FileChanges, TransactionRequest};
        let original =
            read_profile(&self.paths, &baseline.profile_name)?.ok_or_else(key_read_only)?;
        let catalog = CliProfileCatalog::read(&self.paths)?;
        if catalog.fingerprint != baseline.catalog_fingerprint {
            return Err(profile_key_conflict());
        }
        let profile = catalog
            .profiles
            .iter()
            .find(|profile| profile.name == baseline.profile_name)
            .ok_or_else(key_read_only)?;
        let replacement = super::profile_auth::render(
            &original,
            &catalog,
            profile,
            baseline.auth_mode,
            &baseline.variable,
            key,
        )?;
        let environment_changes = if baseline.auth_mode == ProfileAuthMode::EnvKey {
            vec![
                crate::services::transaction_service::coordinated::EnvironmentChange {
                    name: baseline.variable.clone(),
                    expected: baseline.variable_fingerprint,
                    replacement: UserValue::text(key),
                },
            ]
        } else {
            Vec::new()
        };
        self.transactions
            .execute_coordinated_with_preflight(
                CoordinatedRequest {
                    files: TransactionRequest {
                        operation: crate::models::transaction::TransactionOperation::UpdateProvider,
                        provider_id: None,
                        expected_files: Some(baseline.files.clone()),
                        changes: FileChanges::default(),
                    },
                    profiles: vec![ProfileFileChange {
                        name: baseline.profile_name.clone(),
                        expected: Some(original),
                        replacement: Some(replacement),
                    }],
                    environment: environment_changes,
                },
                Some(&*self.environment),
                || {
                    if CliProfileCatalog::read(&self.paths)?.fingerprint
                        != baseline.catalog_fingerprint
                    {
                        return Err(profile_key_conflict());
                    }
                    self.check_unbound(&baseline.profile_name)?;
                    if let Some((variable, fingerprint)) = &baseline.source_variable
                        && self.environment.user_value(variable)?.fingerprint() != *fingerprint
                    {
                        return Err(profile_key_conflict());
                    }
                    confirm_source()
                },
                |_| {
                    confirm_source()?;
                    let catalog = CliProfileCatalog::read(&self.paths)?;
                    let profile = catalog
                        .profiles
                        .iter()
                        .find(|profile| profile.name == baseline.profile_name)
                        .ok_or_else(key_read_only)?;
                    if profile.problem.is_some()
                        || profile.auth_mode != Some(baseline.auth_mode)
                        || match baseline.auth_mode {
                            ProfileAuthMode::BearerToken => profile
                                .bearer_token
                                .as_ref()
                                .is_none_or(|actual| actual.as_str() != key),
                            ProfileAuthMode::EnvKey => {
                                profile.variable.as_deref() != Some(&baseline.variable)
                            }
                        }
                    {
                        return Err(profile_key_conflict());
                    }
                    Ok(())
                },
            )
            .await?;
        let windows_notified =
            baseline.auth_mode == ProfileAuthMode::EnvKey && self.environment.notify_changed();
        Ok(ProfileKeySaved {
            auth_mode: baseline.auth_mode,
            windows_notified,
        })
    }

    pub fn list(&self) -> Result<CliProfileList, AppError> {
        let catalog = CliProfileCatalog::read(&self.paths)?;
        let preferences =
            ProviderPreferenceService::new(self.paths.provider_preferences_file.clone()).load()?;
        let fingerprints = crate::services::connection_state::fingerprints(&self.paths)?;
        let provider_secrets = OnceCell::new();
        let ordered_profiles =
            ordered_cli_profiles(&preferences.cli_profile_order, &catalog.profiles);
        let profiles = ordered_profiles
            .into_iter()
            .map(|profile| {
                let binding = preferences.connections.cli_bindings.get(&profile.name);
                let user_value = profile
                    .variable
                    .as_deref()
                    .filter(|_| profile.problem.is_none())
                    .map(|name| self.environment.user_value(name));
                let mut key_status = self.key_status(
                    &catalog,
                    profile,
                    &provider_secrets,
                    binding.is_some(),
                    user_value.as_ref(),
                );
                let user_key = user_value.as_ref().and_then(|result| result.as_ref().ok());
                if let Some(binding) = binding
                    && let Some(status) = key_status.as_mut()
                {
                    let entry = provider_secrets
                        .get_or_init(|| self.read_provider_secret_store().ok())
                        .as_ref()
                        .and_then(|store| store.connection_keys.get(&binding.connection_id))
                        .and_then(|keys| keys.iter().find(|key| key.id == binding.api_key_id));
                    let matched = entry
                        .filter(|key| match profile.auth_mode {
                            Some(ProfileAuthMode::BearerToken) => profile
                                .bearer_token
                                .as_ref()
                                .is_some_and(|token| token.as_str() == key.api_key),
                            Some(ProfileAuthMode::EnvKey) => user_key
                                .is_some_and(|value| value == &UserValue::text(&key.api_key)),
                            None => false,
                        })
                        .map(|key| key.name.clone());
                    status.matched_key_name.clone_from(&matched);
                    if status.auth_mode == ProfileAuthMode::EnvKey {
                        status.matched_user_key_name = matched;
                    }
                }
                let (model, model_source) = display_model(profile, user_key);
                let (reasoning_effort, reasoning_effort_source) =
                    display_reasoning_effort(profile, user_key);
                let reasoning_effort_options =
                    super::cli_profile_catalog::reasoning_effort_options_for_model(
                        model.as_deref(),
                    );
                CliProfile {
                    name: profile.name.clone(),
                    command: profile.command.clone(),
                    model,
                    model_source,
                    reasoning_effort,
                    reasoning_effort_source,
                    reasoning_effort_options,
                    provider_id: profile.provider_id.clone(),
                    host: profile.host.clone(),
                    variable: profile.variable.clone(),
                    inherits_default: profile.inherits_default,
                    problem: profile.problem,
                    key_status,
                }
            })
            .collect();
        Ok(CliProfileList {
            codex_home: redact(&self.paths.codex_home.display().to_string()),
            profiles,
            group_order: preferences.cli_profile_group_order,
            fingerprints,
            pending_write: self.transactions.profile_key_recovery_pending(),
        })
    }

    pub async fn reorder(
        &self,
        input: ReorderCliProfilesInput,
    ) -> Result<CliProfileList, AppError> {
        if input.profile_names.is_none() && input.group_order.is_none() {
            return Err(invalid_cli_profile_order());
        }
        let catalog = CliProfileCatalog::read(&self.paths)?;
        // 仅从磁盘读取原始偏好，不将内存补全的旧 Provider 连接投影写回磁盘。
        let mut preferences =
            ProviderPreferenceService::new(self.paths.provider_preferences_file.clone()).load()?;
        let next_profile_order = match input.profile_names {
            Some(requested) => Some(validate_cli_profile_order(&requested, &catalog.profiles)?),
            None => None,
        };
        let next_group_order = match input.group_order {
            Some(requested) => Some(validate_cli_profile_group_order(
                &requested,
                &catalog.profiles,
                &preferences,
            )?),
            None => None,
        };
        if let Some(order) = &next_profile_order {
            preferences.cli_profile_order = order.clone();
        }
        if let Some(order) = &next_group_order {
            preferences.cli_profile_group_order = order.clone();
        }
        let expected_profile_order = preferences.cli_profile_order.clone();
        let expected_group_order = preferences.cli_profile_group_order.clone();
        let bytes = serialize_preferences(&preferences)?;

        let preflight_paths = self.paths.clone();
        let preflight_profile_order = next_profile_order.clone();
        let preflight_group_order = next_group_order.clone();
        self.transactions
            .execute_coordinated_with_preflight(
                crate::services::transaction_service::coordinated::CoordinatedRequest {
                    files: crate::services::transaction_service::TransactionRequest {
                        operation:
                            crate::models::transaction::TransactionOperation::ReorderCliProfiles,
                        provider_id: None,
                        expected_files: Some(input.expected_files),
                        changes: crate::services::transaction_service::FileChanges {
                            config: crate::services::transaction_service::FileChange::Unchanged,
                            auth: crate::services::transaction_service::FileChange::Unchanged,
                            providers: crate::services::transaction_service::FileChange::Unchanged,
                            preferences: crate::services::transaction_service::FileChange::Write(
                                bytes,
                            ),
                        },
                    },
                    profiles: Vec::new(),
                    environment: Vec::new(),
                },
                None,
                move || {
                    let latest_catalog = CliProfileCatalog::read(&preflight_paths)?;
                    let latest_preferences = ProviderPreferenceService::new(
                        preflight_paths.provider_preferences_file.clone(),
                    )
                    .load()?;
                    if let Some(requested) = &preflight_profile_order {
                        validate_cli_profile_order(requested, &latest_catalog.profiles)?;
                    }
                    if let Some(requested) = &preflight_group_order {
                        validate_cli_profile_group_order(
                            requested,
                            &latest_catalog.profiles,
                            &latest_preferences,
                        )?;
                    }
                    Ok(())
                },
                move |paths| {
                    let saved =
                        ProviderPreferenceService::new(paths.provider_preferences_file.clone())
                            .load()?;
                    if saved.cli_profile_order != expected_profile_order
                        || saved.cli_profile_group_order != expected_group_order
                    {
                        return Err(AppError::new(
                            "POST_WRITE_VERIFICATION_FAILED",
                            "CLI Profiles 顺序写后验证失败。",
                            "persisted cli profile order does not match expected order",
                        ));
                    }
                    Ok(())
                },
            )
            .await?;
        self.list()
    }

    fn key_status(
        &self,
        catalog: &CliProfileCatalog,
        profile: &ProfileConfig,
        provider_secrets: &OnceCell<Option<ProviderSecretStore>>,
        connection_managed: bool,
        user_value: Option<&Result<UserValue, AppError>>,
    ) -> Option<ProfileKeyStatus> {
        if profile.problem.is_some() {
            return None;
        }
        if profile.auth_mode == Some(ProfileAuthMode::BearerToken) {
            let key = profile.bearer_token.as_deref()?;
            let matched_key_name = if profile.provider_defined_in_base {
                provider_secrets
                    .get_or_init(|| self.read_provider_secret_store().ok())
                    .as_ref()
                    .and_then(|store| store.providers.get(profile.provider_id.as_deref()?))
                    .and_then(|secret| secret.api_keys.iter().find(|entry| entry.api_key == **key))
                    .map(|entry| entry.name.clone())
            } else {
                None
            };
            return Some(ProfileKeyStatus {
                auth_mode: ProfileAuthMode::BearerToken,
                presence: if key.is_empty() {
                    VariablePresence::NotDetected
                } else if valid_profile_key(key) {
                    VariablePresence::Set
                } else {
                    VariablePresence::Unavailable
                },
                matched_key_name,
                inherited: profile.auth_inherited,
                shadowed_token: false,
                user: None,
                relay_process: None,
                matched_user_key_name: None,
                restriction: connection_managed.then_some(KeyRestriction::ConnectionManaged),
                shared_with: Vec::new(),
            });
        }
        let variable = profile.variable.as_deref()?;
        let user_value = user_value?;
        let shared_with = shared_references(catalog, profile, variable);
        let restriction = if connection_managed {
            Some(KeyRestriction::ConnectionManaged)
        } else {
            key_restriction(&*self.environment, variable, &shared_with, user_value)
        };
        let user = match user_value {
            Ok(UserValue::Text(bytes)) if bytes.len() > 2 => VariablePresence::Set,
            Ok(UserValue::Text(_) | UserValue::Missing) => VariablePresence::NotDetected,
            Ok(UserValue::Unsupported) | Err(_) => VariablePresence::Unavailable,
        };
        let matched_user_key_name = if user == VariablePresence::Set
            && profile.provider_defined_in_base
            && let Some(provider_id) = profile.provider_id.as_deref()
            && let Ok(value) = user_value
        {
            provider_secrets
                .get_or_init(|| self.read_provider_secret_store().ok())
                .as_ref()
                .and_then(|store| store.providers.get(provider_id))
                .and_then(|secret| {
                    secret
                        .api_keys
                        .iter()
                        .find(|entry| value == &UserValue::text(&entry.api_key))
                })
                .map(|entry| entry.name.clone())
        } else {
            None
        };
        Some(ProfileKeyStatus {
            auth_mode: ProfileAuthMode::EnvKey,
            presence: user,
            matched_key_name: matched_user_key_name.clone(),
            inherited: profile.auth_inherited,
            shadowed_token: profile.shadowed_token,
            user: Some(user),
            relay_process: Some(match self.environment.process_has_value(variable) {
                Ok(true) => VariablePresence::Set,
                Ok(false) => VariablePresence::NotDetected,
                Err(_) => VariablePresence::Unavailable,
            }),
            matched_user_key_name,
            restriction,
            shared_with,
        })
    }
}

fn contains_profile_secret(
    candidate: &str,
    profile: &ProfileConfig,
    user_value: Option<&UserValue>,
) -> bool {
    let token = profile
        .effective_provider
        .as_ref()
        .and_then(|provider| provider.get("experimental_bearer_token"))
        .and_then(|item| item.as_str());
    let user_key = user_value.and_then(UserValue::secret_text);
    [token, user_key.as_deref().map(String::as_str)]
        .into_iter()
        .flatten()
        .any(|key| !key.is_empty() && candidate.contains(key))
}

fn display_model(
    profile: &ProfileConfig,
    user_value: Option<&UserValue>,
) -> (Option<String>, ProfileModelSource) {
    let Some(model) = &profile.model else {
        return (None, profile.model_source);
    };
    if contains_profile_secret(model, profile, user_value) {
        return (None, ProfileModelSource::Unavailable);
    }
    (Some(model.clone()), profile.model_source)
}

fn display_reasoning_effort(
    profile: &ProfileConfig,
    user_value: Option<&UserValue>,
) -> (Option<String>, ProfileModelSource) {
    let Some(effort) = &profile.reasoning_effort else {
        return (None, profile.reasoning_effort_source);
    };
    if contains_profile_secret(effort, profile, user_value) {
        return (None, ProfileModelSource::Unavailable);
    }
    (Some(effort.clone()), profile.reasoning_effort_source)
}

fn provider_key_fingerprint(entry: &NamedApiKey) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(entry.name.len().to_le_bytes());
    digest.update(entry.name.as_bytes());
    digest.update(entry.api_key.as_bytes());
    digest.finalize().into()
}

fn provider_key_unavailable() -> AppError {
    AppError::new(
        "PROFILE_PROVIDER_KEY_UNAVAILABLE",
        "所选供应商 Key 已变更或不可用，请重新打开设置后重试。",
        "named provider key is not available for this profile edit",
    )
}

fn valid_profile_key(key: &str) -> bool {
    super::profile_auth::valid_key(key)
}

fn key_read_only() -> AppError {
    AppError::new(
        "PROFILE_KEY_READ_ONLY",
        "当前 Profile 的 Key 不适合直接编辑，请刷新后查看原因。",
        "profile key target is not writable",
    )
}

fn expired_edit() -> AppError {
    AppError::new(
        "PROFILE_KEY_EDIT_EXPIRED",
        "编辑已失效，请重新打开 Key 设置。",
        "profile environment edit token is stale",
    )
}

fn ordered_cli_profiles<'a>(
    saved_order: &[String],
    profiles: &'a [ProfileConfig],
) -> Vec<&'a ProfileConfig> {
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::with_capacity(profiles.len());
    for profile_name in saved_order {
        if let Some((index, profile)) = profiles
            .iter()
            .enumerate()
            .find(|(_, item)| item.command.is_some() && item.name == *profile_name)
            && seen.insert(index)
        {
            ordered.push(profile);
        }
    }
    for (index, profile) in profiles.iter().enumerate() {
        if seen.insert(index) {
            ordered.push(profile);
        }
    }
    ordered
}

fn validate_cli_profile_order(
    requested: &[String],
    profiles: &[ProfileConfig],
) -> Result<Vec<String>, AppError> {
    let current_names = profiles
        .iter()
        .filter(|profile| profile.command.is_some())
        .map(|profile| profile.name.clone())
        .collect::<BTreeSet<_>>();
    let mut seen = BTreeSet::new();
    let mut seen_lower = BTreeSet::new();
    for name in requested {
        if !super::cli_profile_catalog::valid_profile_name(name)
            || !seen_lower.insert(name.to_ascii_lowercase())
            || !seen.insert(name.clone())
        {
            return Err(invalid_cli_profile_order());
        }
    }
    if seen != current_names {
        return Err(invalid_cli_profile_order());
    }
    Ok(requested.to_vec())
}

fn validate_cli_profile_group_order(
    requested: &[String],
    profiles: &[ProfileConfig],
    preferences: &ProviderPreferenceStore,
) -> Result<Vec<String>, AppError> {
    let mut active_groups = BTreeSet::new();
    for profile in profiles {
        match preferences.connections.cli_bindings.get(&profile.name) {
            None => {
                active_groups.insert("unlinked".to_owned());
            }
            Some(binding)
                if preferences
                    .connections
                    .profiles
                    .contains_key(&binding.connection_id) =>
            {
                active_groups.insert(format!("connection:{}", binding.connection_id));
            }
            Some(_) => {
                active_groups.insert("unavailable".to_owned());
            }
        }
    }
    let mut seen = BTreeSet::new();
    for group_id in requested {
        if !valid_cli_profile_group_id(group_id) || !seen.insert(group_id.clone()) {
            return Err(invalid_cli_profile_order());
        }
    }
    if seen != active_groups {
        return Err(invalid_cli_profile_order());
    }
    Ok(requested.to_vec())
}

fn invalid_cli_profile_order() -> AppError {
    AppError::new(
        "INVALID_CLI_PROFILE_ORDER",
        "CLI Profiles 排序已变化，请刷新后重试。",
        "cli profile order is not an exact permutation of current profiles or groups",
    )
}

fn profile_file_not_found() -> AppError {
    AppError::new(
        "CLI_PROFILE_NOT_FOUND",
        "未找到该 CLI Profile 配置文件，请刷新列表后重试。",
        "cli profile config file not found",
    )
}

fn unsafe_profile_open_path() -> AppError {
    AppError::new(
        "UNSAFE_PROFILE_PATH",
        "Profile 配置文件路径或文件状态不安全，无法打开。",
        "unsafe cli profile path for open",
    )
}

fn shared_references(
    catalog: &CliProfileCatalog,
    profile: &ProfileConfig,
    variable: &str,
) -> Vec<String> {
    let mut references = Vec::new();
    if catalog
        .default_variable
        .as_deref()
        .is_some_and(|active| active.eq_ignore_ascii_case(variable))
    {
        references.push("全局配置".to_owned());
    }
    references.extend(
        catalog
            .profiles
            .iter()
            .filter(|peer| {
                peer.name != profile.name
                    && peer
                        .variable
                        .as_deref()
                        .is_some_and(|other| other.eq_ignore_ascii_case(variable))
            })
            .map(|peer| peer.name.clone()),
    );
    references
}

fn key_restriction(
    environment: &dyn UserEnvironment,
    variable: &str,
    shared_with: &[String],
    user_value: &Result<UserValue, AppError>,
) -> Option<KeyRestriction> {
    if !shared_with.is_empty() {
        return Some(KeyRestriction::SharedVariable);
    }
    let name = variable.to_ascii_uppercase();
    if !(name
        .strip_suffix("_API_KEY")
        .or_else(|| name.strip_suffix("_TOKEN"))
        .is_some_and(|prefix| prefix.bytes().any(|byte| byte.is_ascii_alphanumeric())))
        || ["OPENAI_", "CODEX_", "GITHUB_", "GH_"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
    {
        return Some(KeyRestriction::NotDedicated);
    }
    match environment.system_has_value(variable) {
        Ok(true) => return Some(KeyRestriction::SystemVariable),
        Ok(false) => {}
        Err(_) => return Some(KeyRestriction::EnvironmentUnavailable),
    }
    match user_value {
        Ok(UserValue::Missing | UserValue::Text(_)) => None,
        Ok(UserValue::Unsupported) => Some(KeyRestriction::UnsupportedValue),
        Err(_) => Some(KeyRestriction::EnvironmentUnavailable),
    }
}

#[cfg(test)]
#[path = "cli_profile_service_tests.rs"]
mod tests;
