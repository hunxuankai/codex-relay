use crate::error::AppError;
use crate::infrastructure::user_environment::{UserEnvironment, desktop_environment};
use crate::models::connection::*;
use crate::models::provider::{
    ProviderApiKeyManagementEntry, ProviderApiKeyManagementState, ProviderApiKeyStatus,
};
use crate::services::connection_state::{ConnectionState, PersistTargets, persist};
use crate::services::connection_store::invalid_connection;
use crate::services::provider_preference_service::{
    NamedBaseUrl, ProviderPreferenceService, normalize_named_base_urls,
};
use crate::services::provider_secret_service::{
    NamedApiKey, ProviderSecret, normalize_named_api_keys,
};
use crate::services::provider_service::ProviderService;
use std::sync::Arc;
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct ConnectionService {
    pub(crate) providers: ProviderService,
    pub(crate) environment: Arc<dyn UserEnvironment>,
}

impl ConnectionService {
    pub(super) fn new(providers: ProviderService) -> Self {
        let environment = desktop_environment(providers.paths());
        Self {
            providers,
            environment,
        }
    }

    pub fn list(&self) -> Result<ConnectionList, AppError> {
        let state = ConnectionState::load(self.providers.paths())?;
        let reference_states = super::connection_reference::inspect(
            &state,
            self.providers.paths(),
            &*self.environment,
        );
        if super::connection_state::fingerprints(self.providers.paths())? != state.fingerprints {
            return Err(connection_conflict());
        }
        let profiles = state
            .preferences
            .connections
            .profiles
            .iter()
            .map(|(id, profile)| ConnectionProfileSummary {
                id: id.clone(),
                name: profile.name.clone(),
                base_urls: profile
                    .base_urls
                    .iter()
                    .map(|url| crate::models::provider::ProviderBaseUrlSummary {
                        id: url.id.clone(),
                        name: url.name.clone(),
                        url: url.url.clone(),
                    })
                    .collect(),
                api_keys: state
                    .secrets
                    .connection_keys
                    .get(id)
                    .into_iter()
                    .flatten()
                    .map(|key| crate::models::provider::ProviderApiKeySummary {
                        id: key.id.clone(),
                        name: key.name.clone(),
                    })
                    .collect(),
                revision: profile.revision,
            })
            .collect();
        let model_options = state
            .preferences
            .connections
            .model_options
            .iter()
            .filter(|options| match &options.target {
                CliModelOptionsTarget::ConnectionKey {
                    connection_id,
                    base_url_id,
                    api_key_id,
                } => {
                    state
                        .preferences
                        .connections
                        .profiles
                        .get(connection_id)
                        .is_some_and(|profile| {
                            profile.base_urls.iter().any(|url| url.id == *base_url_id)
                        })
                        && state
                            .secrets
                            .connection_keys
                            .get(connection_id)
                            .is_some_and(|keys| keys.iter().any(|key| key.id == *api_key_id))
                }
                CliModelOptionsTarget::Profile { .. } => true,
            })
            .cloned()
            .collect();
        Ok(ConnectionList {
            profiles,
            global_bindings: state.preferences.connections.global_bindings,
            cli_bindings: state.preferences.connections.cli_bindings,
            model_options,
            fingerprints: state.fingerprints,
            reference_states,
        })
    }

    pub async fn create(&self, input: CreateConnectionInput) -> Result<ConnectionList, AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        let mut next = before.clone();
        let name = validate_name(&input.name)?;
        if next
            .preferences
            .connections
            .profiles
            .values()
            .any(|profile| profile.name.eq_ignore_ascii_case(&name))
        {
            return Err(duplicate_name());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let base_urls = normalize_named_base_urls(vec![NamedBaseUrl {
            id: uuid::Uuid::new_v4().to_string(),
            name: input.base_url_name,
            url: input.base_url,
        }])?;
        let keys = ProviderSecret::single_named(&input.api_key_name, &input.api_key)?.api_keys;
        next.preferences.connections.profiles.insert(
            id.clone(),
            ConnectionMetadata {
                name,
                base_urls,
                revision: 1,
            },
        );
        next.secrets.connection_keys.insert(id, keys);
        self.commit(&before, next, input.expected_files, &[], None)
            .await
    }

    pub fn keys_for_management(
        &self,
        connection_id: &str,
    ) -> Result<ProviderApiKeyManagementState, AppError> {
        let state = ConnectionState::load(self.providers.paths())?;
        if !state
            .preferences
            .connections
            .profiles
            .contains_key(connection_id)
        {
            return Err(invalid_connection());
        }
        let entries = state
            .secrets
            .connection_keys
            .get(connection_id)
            .into_iter()
            .flatten()
            .map(|key| ProviderApiKeyManagementEntry {
                id: key.id.clone(),
                name: key.name.clone(),
                api_key: key.api_key.clone(),
            })
            .collect();
        Ok(ProviderApiKeyManagementState {
            provider_id: connection_id.into(),
            entries,
            selected_api_key_id: None,
            api_key_status: ProviderApiKeyStatus::Managed,
            fingerprints: state.fingerprints,
        })
    }

    pub async fn save_urls(
        &self,
        input: SaveConnectionUrlsInput,
    ) -> Result<ConnectionList, AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        let mut next = before.clone();
        let name = validate_name(&input.name)?;
        if next
            .preferences
            .connections
            .profiles
            .iter()
            .any(|(id, profile)| {
                id != &input.connection_id && profile.name.eq_ignore_ascii_case(&name)
            })
        {
            return Err(duplicate_name());
        }
        let current = before
            .preferences
            .connections
            .profiles
            .get(&input.connection_id)
            .ok_or_else(invalid_connection)?;
        let entries = input
            .entries
            .into_iter()
            .map(|entry| {
                let id = validate_entry_id(
                    entry.id,
                    current.base_urls.iter().map(|url| url.id.as_str()),
                )?;
                Ok(NamedBaseUrl {
                    id,
                    name: entry.name,
                    url: entry.url,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        let entries = normalize_named_base_urls(entries)?;
        let changed_url_ids = current
            .base_urls
            .iter()
            .filter(|old| {
                !entries
                    .iter()
                    .any(|new| new.id == old.id && new.url == old.url)
            })
            .map(|entry| entry.id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        for binding in before
            .preferences
            .connections
            .global_bindings
            .values()
            .chain(before.preferences.connections.cli_bindings.values())
            .filter(|binding| binding.connection_id == input.connection_id)
        {
            if !entries.iter().any(|entry| entry.id == binding.base_url_id) {
                return Err(in_use());
            }
        }
        next.preferences.connections.model_options.retain(|options| {
            !matches!(
                &options.target,
                CliModelOptionsTarget::ConnectionKey {
                    connection_id,
                    base_url_id,
                    ..
                } if connection_id == &input.connection_id && changed_url_ids.contains(base_url_id)
            )
        });
        let profile = next
            .preferences
            .connections
            .profiles
            .get_mut(&input.connection_id)
            .ok_or_else(invalid_connection)?;
        profile.name = name;
        if profile
            .base_urls
            .iter()
            .map(|url| (&url.id, &url.url))
            .collect::<Vec<_>>()
            != entries
                .iter()
                .map(|url| (&url.id, &url.url))
                .collect::<Vec<_>>()
        {
            profile.revision = profile.revision.saturating_add(1);
        }
        profile.base_urls = entries;
        self.commit(&before, next, input.expected_files, &[], None)
            .await
    }

    pub async fn save_keys(
        &self,
        input: SaveConnectionKeysInput,
    ) -> Result<ConnectionList, AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        if !before
            .preferences
            .connections
            .profiles
            .contains_key(&input.connection_id)
        {
            return Err(invalid_connection());
        }
        let current = before
            .secrets
            .connection_keys
            .get(&input.connection_id)
            .cloned()
            .unwrap_or_default();
        let entries = input
            .entries
            .into_iter()
            .map(|entry| {
                let id = validate_entry_id(entry.id, current.iter().map(|key| key.id.as_str()))?;
                Ok(NamedApiKey {
                    id,
                    name: entry.name,
                    api_key: entry.api_key,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        let first = entries.first().ok_or_else(invalid_connection)?.id.clone();
        let entries = normalize_named_api_keys(entries, &first)?.api_keys;
        for binding in before
            .preferences
            .connections
            .global_bindings
            .values()
            .chain(before.preferences.connections.cli_bindings.values())
            .filter(|binding| binding.connection_id == input.connection_id)
        {
            if !entries.iter().any(|entry| entry.id == binding.api_key_id) {
                return Err(in_use());
            }
        }
        let changed_key_ids = current
            .iter()
            .filter(|old| {
                !entries
                    .iter()
                    .any(|new| new.id == old.id && new.api_key == old.api_key)
            })
            .map(|entry| entry.id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let mut next = before.clone();
        next.preferences.connections.model_options.retain(|options| {
            !matches!(
                &options.target,
                CliModelOptionsTarget::ConnectionKey {
                    connection_id,
                    api_key_id,
                    ..
                } if connection_id == &input.connection_id && changed_key_ids.contains(api_key_id)
            )
        });
        if current
            .iter()
            .map(|key| (&key.id, &key.api_key))
            .collect::<Vec<_>>()
            != entries
                .iter()
                .map(|key| (&key.id, &key.api_key))
                .collect::<Vec<_>>()
        {
            next.preferences
                .connections
                .profiles
                .get_mut(&input.connection_id)
                .ok_or_else(invalid_connection)?
                .revision = before.preferences.connections.profiles[&input.connection_id]
                .revision
                .saturating_add(1);
        }
        next.secrets
            .connection_keys
            .insert(input.connection_id, entries);
        self.commit(&before, next, input.expected_files, &[], None)
            .await
    }

    pub async fn bind_global(
        &self,
        input: BindConnectionInput,
    ) -> Result<ConnectionList, AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        let configs = super::config_service::list_provider_configs(
            &super::config_service::parse_document(&before.config)?,
        )?;
        if !configs.iter().any(|provider| provider.id == input.target) {
            return Err(invalid_connection());
        }
        let mut next = before.clone();
        let binding = binding_from_input(&input);
        next.resolve(&binding)?;
        next.preferences
            .connections
            .global_bindings
            .insert(input.target.clone(), binding);
        self.commit(
            &before,
            next,
            input.expected_files,
            &[],
            Some(&input.target),
        )
        .await
    }

    pub(crate) async fn import_current_key(
        &self,
        input: crate::models::provider::ImportCurrentApiKeyInput,
    ) -> Result<(), AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        if super::config_service::current_provider_id(&super::config_service::parse_document(
            &before.config,
        )?)
        .as_deref()
            != Some(&input.provider_id)
        {
            return Err(invalid_connection());
        }
        let api_key =
            super::auth_service::AuthService::new(self.providers.paths().auth_file.clone())
                .read_api_key()?
                .ok_or_else(invalid_connection)?;
        let mut next = before.clone();
        let binding = next
            .preferences
            .connections
            .global_bindings
            .get_mut(&input.provider_id)
            .ok_or_else(invalid_connection)?;
        let key_id = uuid::Uuid::new_v4().to_string();
        let keys = next
            .secrets
            .connection_keys
            .get_mut(&binding.connection_id)
            .ok_or_else(invalid_connection)?;
        keys.push(NamedApiKey {
            id: key_id.clone(),
            name: input.name,
            api_key,
        });
        *keys = normalize_named_api_keys(keys.clone(), &key_id)?.api_keys;
        binding.api_key_id = key_id;
        let metadata = next
            .preferences
            .connections
            .profiles
            .get_mut(&binding.connection_id)
            .ok_or_else(invalid_connection)?;
        metadata.revision = metadata.revision.saturating_add(1);
        self.commit(&before, next, input.expected_files, &[], None)
            .await?;
        Ok(())
    }

    pub async fn bind_cli(&self, input: BindConnectionInput) -> Result<ConnectionList, AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        if super::transaction_service::coordinated::read_profile(
            self.providers.paths(),
            &input.target,
        )?
        .is_none()
        {
            return Err(invalid_connection());
        }
        let mut next = before.clone();
        let mut binding = binding_from_input(&input);
        let previous = before
            .preferences
            .connections
            .cli_bindings
            .get(&input.target);
        let actual_mode =
            super::cli_profile_catalog::CliProfileCatalog::read(self.providers.paths())?
                .profiles
                .iter()
                .find(|profile| profile.name == input.target)
                .and_then(|profile| profile.auth_mode);
        binding.auth_mode = input
            .auth_mode
            .or(previous.and_then(|binding| binding.auth_mode))
            .or(actual_mode)
            .or(Some(
                crate::models::cli_profile::ProfileAuthMode::BearerToken,
            ));
        if let Some(previous) = previous {
            binding.profile_sha256.clone_from(&previous.profile_sha256);
            if binding.auth_mode == previous.auth_mode {
                binding.variable.clone_from(&previous.variable);
            }
        }
        next.resolve(&binding)?;
        next.preferences
            .connections
            .model_options
            .retain(|options| {
                !matches!(
                    &options.target,
                    CliModelOptionsTarget::Profile { profile_name } if profile_name == &input.target
                )
            });
        next.preferences
            .connections
            .cli_bindings
            .insert(input.target.clone(), binding);
        self.commit(&before, next, input.expected_files, &[input.target], None)
            .await
    }

    pub async fn create_cli_profiles(
        &self,
        input: CreateCliProfilesInput,
    ) -> Result<ConnectionList, AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        if input.expected_files != before.fingerprints {
            return Err(AppError::new(
                "EXTERNAL_MODIFICATION_CONFLICT",
                "关联配置或凭据已变化，请刷新后核对再保存。",
                "connection baseline conflict",
            ));
        }
        if input.entries.is_empty() || input.entries.len() > 64 {
            return Err(invalid_connection());
        }
        let catalog = super::cli_profile_catalog::CliProfileCatalog::read(self.providers.paths())?;
        let mut next = before.clone();
        let mut seen_names = std::collections::BTreeSet::new();
        let mut created_names = Vec::with_capacity(input.entries.len());
        let mut explicit_models = std::collections::BTreeMap::new();

        for entry in input.entries {
            let name = entry.profile_name.trim().to_owned();
            if !super::cli_profile_catalog::valid_profile_name(&name) {
                return Err(AppError::new(
                    "INVALID_CLI_PROFILE_NAME",
                    "Profile 名称仅支持字母、数字、- 和 _，且不超过 240 个字符。",
                    "invalid cli profile name",
                ));
            }
            if !seen_names.insert(name.to_ascii_lowercase()) {
                return Err(AppError::new(
                    "CLI_PROFILE_NAME_CONFLICT",
                    format!("Profile「{name}」与本批次其他条目重名，请使用不同名称。"),
                    "duplicate cli profile name in batch",
                ));
            }
            if let Some(model) = entry
                .model
                .as_deref()
                .map(str::trim)
                .filter(|m| !m.is_empty())
            {
                if !super::cli_profile_catalog::valid_model_id(model) {
                    return Err(AppError::new(
                        "INVALID_MODEL_ID",
                        format!("Profile「{name}」的默认模型名称格式无效，请检查后重试。"),
                        "invalid model id for cli profile",
                    ));
                }
                explicit_models.insert(name.clone(), model.to_owned());
            }
            let existing = super::transaction_service::coordinated::read_profile(
                self.providers.paths(),
                &name,
            )?;
            if let Some(matched) = before
                .preferences
                .connections
                .cli_bindings
                .keys()
                .find(|saved| saved.eq_ignore_ascii_case(&name) && saved.as_str() != name.as_str())
            {
                return Err(AppError::new(
                    "CLI_PROFILE_NAME_CONFLICT",
                    format!(
                        "Profile「{name}」与已有受管 Profile「{matched}」仅大小写不同，请使用原名称「{matched}」并勾选覆盖，或改用新名称。"
                    ),
                    "cli profile name differs only by ASCII case from managed binding",
                ));
            }
            if let Some(matched) = catalog
                .profiles
                .iter()
                .find(|profile| profile.name.eq_ignore_ascii_case(&name) && profile.name != name)
                .map(|profile| profile.name.as_str())
            {
                return Err(AppError::new(
                    "CLI_PROFILE_NAME_CONFLICT",
                    format!(
                        "Profile「{name}」与目录中已有 Profile「{matched}」仅大小写不同，请使用原名称「{matched}」并勾选覆盖，或改用新名称。"
                    ),
                    "cli profile name differs only by ASCII case from existing file",
                ));
            }
            if existing.is_some() && !entry.overwrite_existing {
                return Err(AppError::new(
                    "CLI_PROFILE_NAME_CONFLICT",
                    format!("Profile「{name}」已存在，请改名或勾选“确认覆盖已有 Profile”。"),
                    "cli profile exists without overwrite confirmation",
                ));
            }
            let previous = existing
                .as_ref()
                .and_then(|_| before.preferences.connections.cli_bindings.get(&name));
            let auth_mode = entry
                .auth_mode
                .or(previous.and_then(|binding| binding.auth_mode))
                .unwrap_or(crate::models::cli_profile::ProfileAuthMode::BearerToken);
            let binding = ConnectionBinding {
                connection_id: input.connection_id.clone(),
                base_url_id: input.base_url_id.clone(),
                api_key_id: entry.api_key_id,
                auth_mode: Some(auth_mode),
                variable: previous
                    .filter(|binding| binding.auth_mode == Some(auth_mode))
                    .and_then(|binding| binding.variable.clone()),
                profile_sha256: previous.and_then(|binding| binding.profile_sha256.clone()),
            };
            next.resolve(&binding)?;
            next.preferences
                .connections
                .model_options
                .retain(|options| {
                    !matches!(
                        &options.target,
                        CliModelOptionsTarget::Profile { profile_name } if profile_name == &name
                    )
                });
            next.preferences
                .connections
                .cli_bindings
                .insert(name.clone(), binding);
            created_names.push(name);
        }

        self.commit_with_models(
            &before,
            next,
            input.expected_files,
            &created_names,
            None,
            &explicit_models,
        )
        .await
    }

    pub async fn update_cli_profile_model_options(
        &self,
        input: UpdateCliProfileModelOptionsInput,
    ) -> Result<ConnectionList, AppError> {
        if !super::cli_profile_catalog::valid_profile_name(&input.profile_name) {
            return Err(AppError::new(
                "INVALID_CLI_PROFILE_NAME",
                "Profile 名称格式无效。",
                "invalid profile name for model options",
            ));
        }
        if !super::cli_profile_catalog::valid_model_id(&input.model_id) {
            return Err(invalid_model_candidate());
        }
        let before = ConnectionState::load(self.providers.paths())?;
        if input.expected_files != before.fingerprints {
            return Err(AppError::new(
                "EXTERNAL_MODIFICATION_CONFLICT",
                "配置或模型候选已变化，请刷新后重试。",
                "model options baseline conflict",
            ));
        }
        let paths = self.providers.paths();
        let read_profile_hash = || {
            Ok::<_, AppError>(
                super::transaction_service::coordinated::read_profile(paths, &input.profile_name)?
                    .as_deref()
                    .map(super::connection_state::digest),
            )
        };
        let expected_profile = read_profile_hash()?.ok_or_else(|| {
            AppError::new(
                "CLI_PROFILE_NOT_FOUND",
                "未找到该 CLI Profile，请刷新列表后重试。",
                "profile file missing while updating model options",
            )
        })?;
        let target = if let Some(binding) = before
            .preferences
            .connections
            .cli_bindings
            .get(&input.profile_name)
        {
            let (_, key) = before.resolve(binding)?;
            if input.action == CliModelOptionsAction::Add && input.model_id.contains(key) {
                return Err(invalid_model_candidate());
            }
            CliModelOptionsTarget::ConnectionKey {
                connection_id: binding.connection_id.clone(),
                base_url_id: binding.base_url_id.clone(),
                api_key_id: binding.api_key_id.clone(),
            }
        } else {
            CliModelOptionsTarget::Profile {
                profile_name: input.profile_name.clone(),
            }
        };
        let mut model_options = before.preferences.connections.model_options;
        let position = model_options
            .iter()
            .position(|options| options.target == target);
        match input.action {
            CliModelOptionsAction::Add => {
                if let Some(index) = position {
                    let options = &mut model_options[index];
                    if !options.manual_models.contains(&input.model_id) {
                        if options.manual_models.len() >= MAX_CLI_MODEL_OPTIONS {
                            return Err(model_options_limit());
                        }
                        options.manual_models.push(input.model_id);
                    }
                } else {
                    model_options.push(SavedCliModelOptions {
                        target,
                        manual_models: vec![input.model_id],
                        fetched_models: Vec::new(),
                        fetched_at: None,
                    });
                }
            }
            CliModelOptionsAction::Remove => {
                if let Some(index) = position {
                    let options = &mut model_options[index];
                    options
                        .manual_models
                        .retain(|model| model != &input.model_id);
                    if options.manual_models.is_empty() && options.fetched_models.is_empty() {
                        model_options.remove(index);
                    }
                }
            }
        }
        self.save_model_options(model_options, input.expected_files, || {
            if read_profile_hash()?.as_ref() != Some(&expected_profile) {
                return Err(connection_conflict());
            }
            Ok(())
        })
        .await
    }

    pub async fn fetch_cli_profile_models<G>(
        &self,
        input: FetchCliProfileModelsInput,
        begin_application_write: impl FnOnce() -> Result<G, AppError>,
    ) -> Result<ConnectionList, AppError>
    where
        G: Send,
    {
        if !super::cli_profile_catalog::valid_profile_name(&input.profile_name) {
            return Err(AppError::new(
                "INVALID_CLI_PROFILE_NAME",
                "Profile 名称格式无效。",
                "invalid profile name for model fetch",
            ));
        }
        let before = ConnectionState::load(self.providers.paths())?;
        if input.expected_files != before.fingerprints {
            return Err(connection_conflict());
        }
        let binding = before
            .preferences
            .connections
            .cli_bindings
            .get(&input.profile_name)
            .cloned()
            .ok_or_else(profile_connection_required)?;
        let (base_url, api_key) = before.resolve(&binding)?;
        let catalog = super::cli_profile_catalog::CliProfileCatalog::read(self.providers.paths())?;
        if !super::connection_state::binding_intact(
            self.providers.paths(),
            &*self.environment,
            &input.profile_name,
            &binding,
            api_key,
        )? {
            return Err(connection_conflict());
        }
        let actual_url = profile_base_url(&catalog, &input.profile_name);
        if actual_url != Some(base_url) {
            return Err(connection_conflict());
        }
        let proxy = if input.use_proxy {
            let settings =
                super::settings_service::SettingsService::new(self.providers.paths().clone())
                    .load_read_only()?;
            if !settings.network_proxy.enabled || settings.network_proxy.url.is_empty() {
                return Err(AppError::new(
                    "MODEL_PROXY_DISABLED",
                    "请先在设置中启用 Relay 网络代理。",
                    "model proxy requested while Relay proxy is disabled",
                ));
            }
            Some(settings.network_proxy.url)
        } else {
            None
        };
        let models = crate::infrastructure::model_http::fetch_models(
            base_url,
            api_key,
            proxy.as_deref(),
            super::cli_profile_catalog::valid_model_id,
        )
        .await
        .map_err(model_fetch_error)?;

        let current = ConnectionState::load(self.providers.paths())?;
        if current.fingerprints != input.expected_files
            || current
                .preferences
                .connections
                .cli_bindings
                .get(&input.profile_name)
                != Some(&binding)
        {
            return Err(connection_conflict());
        }
        let (current_url, current_key) = current.resolve(&binding)?;
        if current_url != base_url || current_key != api_key {
            return Err(connection_conflict());
        }
        let current_catalog =
            super::cli_profile_catalog::CliProfileCatalog::read(self.providers.paths())?;
        if profile_base_url(&current_catalog, &input.profile_name) != Some(base_url)
            || !super::connection_state::binding_intact(
                self.providers.paths(),
                &*self.environment,
                &input.profile_name,
                &binding,
                current_key,
            )?
        {
            return Err(connection_conflict());
        }
        let revision = current
            .preferences
            .connections
            .profiles
            .get(&binding.connection_id)
            .ok_or_else(invalid_connection)?
            .revision;
        let before_revision = before
            .preferences
            .connections
            .profiles
            .get(&binding.connection_id)
            .ok_or_else(invalid_connection)?
            .revision;
        if revision != before_revision {
            return Err(connection_conflict());
        }

        let target = CliModelOptionsTarget::ConnectionKey {
            connection_id: binding.connection_id.clone(),
            base_url_id: binding.base_url_id.clone(),
            api_key_id: binding.api_key_id.clone(),
        };
        let mut model_options = current.preferences.connections.model_options;
        if let Some(options) = model_options
            .iter_mut()
            .find(|options| options.target == target)
        {
            options.fetched_models = models;
            options.fetched_at = Some(chrono::Utc::now().to_rfc3339());
        } else {
            model_options.push(SavedCliModelOptions {
                target,
                manual_models: Vec::new(),
                fetched_models: models,
                fetched_at: Some(chrono::Utc::now().to_rfc3339()),
            });
        }
        let _application_write = begin_application_write()?;
        let expected_files = input.expected_files;
        let paths = self.providers.paths().clone();
        let environment = self.environment.clone();
        let profile_name = input.profile_name;
        let expected_binding = binding.clone();
        let expected_url = base_url.to_owned();
        let expected_key = Zeroizing::new(api_key.to_owned());
        self.save_model_options(model_options, expected_files.clone(), move || {
            let latest = ConnectionState::load(&paths)?;
            if latest.fingerprints != expected_files
                || latest
                    .preferences
                    .connections
                    .cli_bindings
                    .get(&profile_name)
                    != Some(&expected_binding)
            {
                return Err(connection_conflict());
            }
            let (url, key) = latest.resolve(&expected_binding)?;
            let catalog = super::cli_profile_catalog::CliProfileCatalog::read(&paths)?;
            if url != expected_url
                || key != expected_key.as_str()
                || profile_base_url(&catalog, &profile_name) != Some(expected_url.as_str())
                || !super::connection_state::binding_intact(
                    &paths,
                    &*environment,
                    &profile_name,
                    &expected_binding,
                    key,
                )?
            {
                return Err(connection_conflict());
            }
            Ok(())
        })
        .await
    }

    async fn save_model_options<P>(
        &self,
        model_options: Vec<SavedCliModelOptions>,
        expected_files: crate::infrastructure::file_fingerprint::FileSetFingerprint,
        preflight: P,
    ) -> Result<ConnectionList, AppError>
    where
        P: Fn() -> Result<(), AppError> + Send + Sync,
    {
        // 旧 Provider 的连接和 Key 在内存中成对投影；仅写回磁盘偏好中的候选。
        let mut preferences = ProviderPreferenceService::new(
            self.providers.paths().provider_preferences_file.clone(),
        )
        .load()?;
        preferences.connections.model_options = model_options;
        let bytes = crate::services::provider_preference_service::serialize_store(&preferences)?;
        self.providers
            .transaction_service
            .execute_coordinated_with_preflight(
                super::transaction_service::coordinated::CoordinatedRequest {
                    files: super::transaction_service::TransactionRequest {
                        operation: crate::models::transaction::TransactionOperation::UpdateProvider,
                        provider_id: None,
                        expected_files: Some(expected_files),
                        changes: super::transaction_service::FileChanges {
                            config: super::transaction_service::FileChange::Unchanged,
                            auth: super::transaction_service::FileChange::Unchanged,
                            providers: super::transaction_service::FileChange::Unchanged,
                            preferences: super::transaction_service::FileChange::Write(bytes),
                        },
                    },
                    profiles: Vec::new(),
                    environment: Vec::new(),
                },
                None,
                preflight,
                |_| Ok(()),
            )
            .await?;
        self.list()
    }

    pub async fn apply_cli_profile_model(
        &self,
        input: ApplyCliProfileModelInput,
    ) -> Result<ConnectionList, AppError> {
        if !super::cli_profile_catalog::valid_profile_name(&input.profile_name) {
            return Err(AppError::new(
                "INVALID_CLI_PROFILE_NAME",
                "Profile 名称格式无效。",
                "invalid profile name for model apply",
            ));
        }
        if !super::cli_profile_catalog::valid_model_id(&input.model_id) {
            return Err(invalid_model_candidate());
        }
        let model_id = input.model_id;
        let verify_model = model_id.clone();
        self.apply_cli_profile_document_update(
            input.profile_name,
            input.expected_files,
            "apply profile model baseline conflict",
            |before, profile_name, doc| {
                if let Some(binding) = before
                    .preferences
                    .connections
                    .cli_bindings
                    .get(profile_name)
                    && let Ok((_, key)) = before.resolve(binding)
                    && !key.is_empty()
                    && model_id.contains(key)
                {
                    return Err(invalid_model_candidate());
                }
                if document_contains_secret_in_model(doc, &model_id) {
                    return Err(invalid_model_candidate());
                }
                doc["model"] = toml_edit::value(&model_id);
                Ok(())
            },
            move |parsed| {
                parsed.get("model").and_then(toml_edit::Item::as_str) == Some(verify_model.as_str())
            },
        )
        .await
    }

    pub async fn apply_cli_profile_reasoning_effort(
        &self,
        input: ApplyCliProfileReasoningEffortInput,
    ) -> Result<ConnectionList, AppError> {
        if !super::cli_profile_catalog::valid_profile_name(&input.profile_name) {
            return Err(AppError::new(
                "INVALID_CLI_PROFILE_NAME",
                "Profile 名称格式无效。",
                "invalid profile name for reasoning effort apply",
            ));
        }
        if let Some(effort) = input.reasoning_effort.as_deref()
            && !super::cli_profile_catalog::valid_cli_reasoning_effort(effort)
        {
            return Err(AppError::new(
                "INVALID_MODEL_REASONING_EFFORT",
                "推理等级无效，请选择受支持的等级。",
                "invalid cli profile reasoning effort",
            ));
        }
        let reasoning_effort = input.reasoning_effort;
        let verify_effort = reasoning_effort.clone();
        self.apply_cli_profile_document_update(
            input.profile_name,
            input.expected_files,
            "apply profile reasoning effort baseline conflict",
            |_before, _profile_name, doc| {
                match reasoning_effort.as_deref() {
                    Some(effort) => super::config_service::set_value_preserving_decor(
                        doc.as_table_mut(),
                        "model_reasoning_effort",
                        toml_edit::value(effort),
                    ),
                    None => {
                        doc.remove("model_reasoning_effort");
                    }
                }
                Ok(())
            },
            move |parsed| {
                parsed
                    .get("model_reasoning_effort")
                    .and_then(toml_edit::Item::as_str)
                    == verify_effort.as_deref()
            },
        )
        .await
    }

    async fn apply_cli_profile_document_update<F, V>(
        &self,
        profile_name: String,
        expected_files: crate::infrastructure::file_fingerprint::FileSetFingerprint,
        conflict_detail: &str,
        mutate_doc: F,
        verify_doc: V,
    ) -> Result<ConnectionList, AppError>
    where
        F: FnOnce(&ConnectionState, &str, &mut toml_edit::DocumentMut) -> Result<(), AppError>,
        V: Fn(&toml_edit::DocumentMut) -> bool + Send + Sync + 'static,
    {
        let before = ConnectionState::load(self.providers.paths())?;
        if expected_files != before.fingerprints {
            return Err(AppError::new(
                "EXTERNAL_MODIFICATION_CONFLICT",
                "配置或关联信息已变化，请刷新后重试。",
                conflict_detail,
            ));
        }
        let paths = self.providers.paths();
        let original = super::transaction_service::coordinated::read_profile(paths, &profile_name)?
            .ok_or_else(|| {
                AppError::new(
                    "CLI_PROFILE_NOT_FOUND",
                    "未找到该 CLI Profile，请刷新列表后重试。",
                    "profile file missing while updating profile configuration",
                )
            })?;
        let source = std::str::from_utf8(&original).map_err(|_| {
            AppError::new(
                "INVALID_CONFIG_TOML",
                "Profile 配置文件不是有效的 UTF-8 文本，未修改。",
                "cli profile config is not valid utf-8",
            )
        })?;
        let mut doc = super::config_service::parse_document(source)?;
        mutate_doc(&before, &profile_name, &mut doc)?;
        let replacement = doc.to_string().into_bytes();

        let original_hash = super::connection_state::digest(&original);
        let replacement_hash = super::connection_state::digest(&replacement);
        // 仅从磁盘原始偏好读取基线，不把内存补全的旧 Provider 投影单独写回。
        let mut disk_preferences =
            ProviderPreferenceService::new(paths.provider_preferences_file.clone()).load()?;
        let expected_binding = disk_preferences
            .connections
            .cli_bindings
            .get(&profile_name)
            .cloned();
        let sync_binding_hash = expected_binding.as_ref().is_some_and(|binding| {
            binding.profile_sha256.as_deref() == Some(original_hash.as_str())
        });
        let preferences_change = if sync_binding_hash {
            if let Some(binding) = disk_preferences
                .connections
                .cli_bindings
                .get_mut(&profile_name)
            {
                binding.profile_sha256 = Some(replacement_hash.clone());
            }
            super::transaction_service::FileChange::Write(
                super::provider_preference_service::serialize_store(&disk_preferences)?,
            )
        } else {
            super::transaction_service::FileChange::Unchanged
        };

        let preflight_paths = paths.clone();
        let preflight_name = profile_name.clone();
        let verify_name = profile_name.clone();
        let verify_hash = replacement_hash;

        self.providers
            .transaction_service
            .execute_coordinated_with_preflight(
                super::transaction_service::coordinated::CoordinatedRequest {
                    files: super::transaction_service::TransactionRequest {
                        operation: crate::models::transaction::TransactionOperation::UpdateProvider,
                        provider_id: None,
                        expected_files: Some(expected_files),
                        changes: super::transaction_service::FileChanges {
                            config: super::transaction_service::FileChange::Unchanged,
                            auth: super::transaction_service::FileChange::Unchanged,
                            providers: super::transaction_service::FileChange::Unchanged,
                            preferences: preferences_change,
                        },
                    },
                    profiles: vec![super::transaction_service::coordinated::ProfileFileChange {
                        name: profile_name,
                        expected: Some(original),
                        replacement: Some(replacement),
                    }],
                    environment: Vec::new(),
                },
                None,
                move || {
                    let latest = ProviderPreferenceService::new(
                        preflight_paths.provider_preferences_file.clone(),
                    )
                    .load()?;
                    if latest.connections.cli_bindings.get(&preflight_name)
                        != expected_binding.as_ref()
                    {
                        return Err(connection_conflict());
                    }
                    Ok(())
                },
                move |paths| {
                    let actual =
                        super::transaction_service::coordinated::read_profile(paths, &verify_name)?
                            .ok_or_else(connection_conflict)?;
                    let text = std::str::from_utf8(&actual).map_err(|_| connection_conflict())?;
                    let parsed = super::config_service::parse_document(text)?;
                    if !verify_doc(&parsed) {
                        return Err(connection_conflict());
                    }
                    if sync_binding_hash {
                        let actual_hash = super::connection_state::digest(&actual);
                        let saved =
                            ProviderPreferenceService::new(paths.provider_preferences_file.clone())
                                .load()?;
                        if actual_hash != verify_hash
                            || saved
                                .connections
                                .cli_bindings
                                .get(&verify_name)
                                .and_then(|binding| binding.profile_sha256.as_deref())
                                != Some(verify_hash.as_str())
                        {
                            return Err(connection_conflict());
                        }
                    }
                    Ok(())
                },
            )
            .await?;
        self.list()
    }

    pub async fn delete_cli_profile(
        &self,
        profile_name: &str,
        expected: crate::infrastructure::file_fingerprint::FileSetFingerprint,
    ) -> Result<ConnectionList, AppError> {
        if !super::cli_profile_catalog::valid_profile_name(profile_name) {
            return Err(AppError::new(
                "UNSAFE_PROFILE_PATH",
                "Profile 名称、路径或文件状态不安全，尚未删除。",
                "unsafe cli profile name for deletion",
            ));
        }
        let before = ConnectionState::load(self.providers.paths())?;
        if expected != before.fingerprints {
            return Err(AppError::new(
                "EXTERNAL_MODIFICATION_CONFLICT",
                "关联配置或凭据已变化，请刷新后核对再删除。",
                "connection baseline conflict before cli profile delete",
            ));
        }
        let original = super::transaction_service::coordinated::read_profile(
            self.providers.paths(),
            profile_name,
        )?;
        let had_binding = before
            .preferences
            .connections
            .cli_bindings
            .contains_key(profile_name);
        let had_group = before
            .preferences
            .connections
            .model_groups
            .contains_key(profile_name);
        let had_profile_options = before.preferences.connections.model_options.iter().any(
            |options| {
                matches!(
                    &options.target,
                    CliModelOptionsTarget::Profile { profile_name: owner } if owner == profile_name
                )
            },
        );
        let had_order = before
            .preferences
            .cli_profile_order
            .iter()
            .any(|name| name == profile_name);
        if original.is_none() && !had_binding && !had_group {
            return Err(AppError::new(
                "CLI_PROFILE_NOT_FOUND",
                format!("未找到 Profile「{profile_name}」，可能已被删除，请刷新列表。"),
                "cli profile not found",
            ));
        }

        let mut next = before.clone();
        next.preferences
            .cli_profile_order
            .retain(|name| name != profile_name);
        next.preferences
            .connections
            .cli_bindings
            .remove(profile_name);
        next.preferences
            .connections
            .model_groups
            .remove(profile_name);
        next.preferences
            .connections
            .model_options
            .retain(|options| {
                !matches!(
                    &options.target,
                    CliModelOptionsTarget::Profile { profile_name: owner } if owner == profile_name
                )
            });

        let changes =
            if had_binding || had_group || original.is_some() || had_profile_options || had_order {
                for id in next.preferences.connections.global_bindings.keys() {
                    next.secrets.providers.remove(id);
                    if let Some(private) = next.preferences.providers.get_mut(id) {
                        private.base_urls.clear();
                    }
                }
                super::transaction_service::FileChanges {
                    config: super::transaction_service::FileChange::Unchanged,
                    auth: super::transaction_service::FileChange::Unchanged,
                    providers: super::transaction_service::FileChange::Write(
                        super::provider_secret_service::serialize_store(&next.secrets)?,
                    ),
                    preferences: super::transaction_service::FileChange::Write(
                        super::provider_preference_service::serialize_store(&next.preferences)?,
                    ),
                }
            } else {
                super::transaction_service::FileChanges {
                    config: super::transaction_service::FileChange::Unchanged,
                    auth: super::transaction_service::FileChange::Unchanged,
                    providers: super::transaction_service::FileChange::Unchanged,
                    preferences: super::transaction_service::FileChange::Unchanged,
                }
            };

        let profiles = if original.is_some() {
            vec![super::transaction_service::coordinated::ProfileFileChange {
                name: profile_name.to_owned(),
                expected: original,
                replacement: None,
            }]
        } else {
            Vec::new()
        };
        let target_name = profile_name.to_owned();
        self.providers
            .transaction_service
            .execute_coordinated(
                super::transaction_service::coordinated::CoordinatedRequest {
                    files: super::transaction_service::TransactionRequest {
                        operation: crate::models::transaction::TransactionOperation::UpdateProvider,
                        provider_id: None,
                        expected_files: Some(expected),
                        changes,
                    },
                    profiles,
                    environment: Vec::new(),
                },
                None,
                move |paths| {
                    if super::transaction_service::coordinated::read_profile(paths, &target_name)?
                        .is_some()
                    {
                        return Err(AppError::new(
                            "EXTERNAL_MODIFICATION_CONFLICT",
                            "未能确认 Profile 文件已删除，请刷新后核对。",
                            "deleted cli profile still exists",
                        ));
                    }
                    Ok(())
                },
            )
            .await?;
        self.list()
    }

    pub async fn delete(
        &self,
        connection_id: &str,
        expected: crate::infrastructure::file_fingerprint::FileSetFingerprint,
    ) -> Result<ConnectionList, AppError> {
        let before = ConnectionState::load(self.providers.paths())?;
        if super::config_service::list_provider_configs(&super::config_service::parse_document(
            &before.config,
        )?)?
        .iter()
        .any(|provider| {
            provider.id == connection_id
                && !before
                    .preferences
                    .connections
                    .global_bindings
                    .contains_key(connection_id)
        }) {
            return Err(in_use());
        }
        if before
            .preferences
            .connections
            .global_bindings
            .values()
            .chain(before.preferences.connections.cli_bindings.values())
            .any(|binding| binding.connection_id == connection_id)
        {
            return Err(in_use());
        }
        let mut next = before.clone();
        next.preferences
            .connections
            .profiles
            .remove(connection_id)
            .ok_or_else(invalid_connection)?;
        next.preferences
            .connections
            .remove_connection_models(connection_id);
        let group_id = format!("connection:{connection_id}");
        next.preferences
            .cli_profile_group_order
            .retain(|id| id != &group_id);
        next.secrets.connection_keys.remove(connection_id);
        self.commit(&before, next, expected, &[], None).await
    }

    pub(crate) async fn commit(
        &self,
        before: &ConnectionState,
        next: ConnectionState,
        expected: crate::infrastructure::file_fingerprint::FileSetFingerprint,
        new_cli: &[String],
        global_target: Option<&str>,
    ) -> Result<ConnectionList, AppError> {
        self.commit_with_models(
            before,
            next,
            expected,
            new_cli,
            global_target,
            &std::collections::BTreeMap::new(),
        )
        .await
    }

    pub(crate) async fn commit_with_models(
        &self,
        before: &ConnectionState,
        next: ConnectionState,
        expected: crate::infrastructure::file_fingerprint::FileSetFingerprint,
        new_cli: &[String],
        global_target: Option<&str>,
        explicit_models: &std::collections::BTreeMap<String, String>,
    ) -> Result<ConnectionList, AppError> {
        persist(
            &self.providers.transaction_service,
            &*self.environment,
            before,
            next,
            expected,
            PersistTargets {
                new_cli,
                global_target,
                explicit_models,
            },
        )
        .await?;
        self.list()
    }
}

fn binding_from_input(input: &BindConnectionInput) -> ConnectionBinding {
    ConnectionBinding {
        connection_id: input.connection_id.clone(),
        base_url_id: input.base_url_id.clone(),
        api_key_id: input.api_key_id.clone(),
        auth_mode: None,
        variable: None,
        profile_sha256: None,
    }
}

fn validate_name(name: &str) -> Result<String, AppError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(AppError::new(
            "INVALID_CONNECTION_NAME",
            "请输入有效的档案名称。",
            "invalid connection name",
        ));
    }
    Ok(name.into())
}

fn duplicate_name() -> AppError {
    AppError::new(
        "DUPLICATE_CONNECTION_NAME",
        "档案名称不能重复。",
        "duplicate connection name",
    )
}
fn profile_base_url<'a>(
    catalog: &'a super::cli_profile_catalog::CliProfileCatalog,
    name: &str,
) -> Option<&'a str> {
    catalog
        .profiles
        .iter()
        .find(|profile| profile.name == name)?
        .effective_provider
        .as_ref()?
        .as_table_like()?
        .get("base_url")?
        .as_str()
}

fn document_contains_secret_in_model(doc: &toml_edit::DocumentMut, model_id: &str) -> bool {
    doc.get("model_providers")
        .and_then(toml_edit::Item::as_table_like)
        .is_some_and(|providers| {
            providers.iter().any(|(_, item)| {
                item.as_table_like()
                    .and_then(|table| table.get("experimental_bearer_token"))
                    .and_then(toml_edit::Item::as_str)
                    .is_some_and(|token| !token.is_empty() && model_id.contains(token))
            })
        })
}

fn profile_connection_required() -> AppError {
    AppError::new(
        "PROFILE_CONNECTION_REQUIRED",
        "请先为此 Profile 关联连接档案，再获取模型列表。",
        "model fetch requires a CLI profile connection binding",
    )
}

fn connection_conflict() -> AppError {
    AppError::new(
        "EXTERNAL_MODIFICATION_CONFLICT",
        "Profile 或连接信息已变化，请刷新后重试。",
        "model options source changed before persistence",
    )
}

fn model_fetch_error(error: crate::infrastructure::model_http::ModelFetchError) -> AppError {
    use crate::infrastructure::model_http::ModelFetchError;
    let (code, message, detail) = match error {
        ModelFetchError::InvalidEndpoint => (
            "MODEL_LIST_INVALID_ENDPOINT",
            "连接档案地址不适用于模型列表请求。",
            "invalid model endpoint",
        ),
        ModelFetchError::RequestBuild => (
            "MODEL_LIST_REQUEST_FAILED",
            "无法准备模型列表请求。",
            "model request construction failed",
        ),
        ModelFetchError::Network => (
            "MODEL_LIST_NETWORK_FAILED",
            "无法连接模型列表地址，请检查网络后重试。",
            "model list network error",
        ),
        ModelFetchError::Timeout => (
            "MODEL_LIST_TIMEOUT",
            "获取模型列表超时，请稍后重试或手动添加模型。",
            "model list request timed out",
        ),
        ModelFetchError::Auth => (
            "MODEL_LIST_AUTH_FAILED",
            "此 Key 无法读取模型列表，请手动添加模型。",
            "model list authorization failed",
        ),
        ModelFetchError::EndpointMissing => (
            "MODEL_LIST_UNSUPPORTED",
            "此地址不提供模型列表，请手动添加模型。",
            "model list endpoint is unsupported",
        ),
        ModelFetchError::RateLimited => (
            "MODEL_LIST_RATE_LIMITED",
            "模型列表请求过于频繁，请稍后重试。",
            "model list request was rate limited",
        ),
        ModelFetchError::Redirect => (
            "MODEL_LIST_REDIRECT_REJECTED",
            "模型列表地址返回了不受支持的重定向。",
            "model list redirect rejected",
        ),
        ModelFetchError::Http => (
            "MODEL_LIST_HTTP_FAILED",
            "模型列表服务返回失败状态，请手动添加模型。",
            "model list HTTP status failed",
        ),
        ModelFetchError::ResponseTooLarge => (
            "MODEL_LIST_RESPONSE_TOO_LARGE",
            "模型列表响应过大，未保存结果。",
            "model list response exceeded size limit",
        ),
        ModelFetchError::ResponseInvalid => (
            "MODEL_LIST_RESPONSE_INVALID",
            "模型列表响应格式无法识别，未保存结果。",
            "model list response shape invalid",
        ),
        ModelFetchError::InvalidModelId => (
            "MODEL_LIST_MODEL_ID_INVALID",
            "返回的模型标识不安全，未保存结果。",
            "model list contained an invalid or sensitive model id",
        ),
    };
    AppError::new(code, message, detail)
}

fn invalid_model_candidate() -> AppError {
    AppError::new(
        "INVALID_MODEL_ID",
        "模型标识无效或包含敏感内容，请检查后重试。",
        "invalid cli model candidate",
    )
}

fn model_options_limit() -> AppError {
    AppError::new(
        "CLI_MODEL_OPTIONS_LIMIT",
        "该来源的手动模型候选已达到上限。",
        "manual model options limit reached",
    )
}

fn in_use() -> AppError {
    AppError::new(
        "CONNECTION_ENTRY_IN_USE",
        "此档案或条目仍被配置引用，请先解除关联或改选。",
        "connection entry is referenced",
    )
}

fn validate_entry_id<'a>(
    id: Option<String>,
    allowed: impl Iterator<Item = &'a str>,
) -> Result<String, AppError> {
    match id {
        Some(id) if allowed.into_iter().any(|known| known == id) => Ok(id),
        Some(_) => Err(invalid_connection()),
        None => Ok(uuid::Uuid::new_v4().to_string()),
    }
}
