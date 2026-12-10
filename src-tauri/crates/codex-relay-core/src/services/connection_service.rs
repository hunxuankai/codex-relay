use crate::error::AppError;
use crate::infrastructure::user_environment::{UserEnvironment, desktop_environment};
use crate::models::connection::*;
use crate::models::provider::{
    ProviderApiKeyManagementEntry, ProviderApiKeyManagementState, ProviderApiKeyStatus,
};
use crate::services::connection_state::{ConnectionState, PersistTargets, persist};
use crate::services::connection_store::invalid_connection;
use crate::services::provider_preference_service::{NamedBaseUrl, normalize_named_base_urls};
use crate::services::provider_secret_service::{
    NamedApiKey, ProviderSecret, normalize_named_api_keys,
};
use crate::services::provider_service::ProviderService;
use std::sync::Arc;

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
        Ok(ConnectionList {
            profiles,
            global_bindings: state.preferences.connections.global_bindings,
            cli_bindings: state.preferences.connections.cli_bindings,
            fingerprints: state.fingerprints,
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
        let mut next = before.clone();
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
        if original.is_none() && !had_binding && !had_group {
            return Err(AppError::new(
                "CLI_PROFILE_NOT_FOUND",
                format!("未找到 Profile「{profile_name}」，可能已被删除，请刷新列表。"),
                "cli profile not found",
            ));
        }

        let mut next = before.clone();
        next.preferences
            .connections
            .cli_bindings
            .remove(profile_name);
        next.preferences
            .connections
            .model_groups
            .remove(profile_name);

        let changes = if had_binding || had_group {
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
            .model_groups
            .retain(|_, group| group.connection_id != connection_id);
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
