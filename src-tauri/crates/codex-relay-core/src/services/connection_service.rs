use crate::error::AppError;
use crate::infrastructure::user_environment::{UserEnvironment, desktop_environment};
use crate::models::connection::*;
use crate::models::provider::{
    ProviderApiKeyManagementEntry, ProviderApiKeyManagementState, ProviderApiKeyStatus,
};
use crate::services::connection_state::{ConnectionState, persist};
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
        persist(
            &self.providers.transaction_service,
            &*self.environment,
            before,
            next,
            expected,
            new_cli,
            global_target,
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
