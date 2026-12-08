use super::connection_store::{hydrate, invalid_connection};
use super::provider_preference_service::{
    ProviderPreferenceService, ProviderPreferenceStore, serialize_store as preferences_json,
};
use super::provider_secret_service::{
    ProviderSecretService, ProviderSecretStore, serialize_store as secrets_json,
};
use super::transaction_service::coordinated::{
    CoordinatedRequest, EnvironmentChange, ProfileFileChange, read_profile,
};
use super::transaction_service::{FileChange, FileChanges, TransactionRequest, TransactionService};
use crate::error::AppError;
use crate::infrastructure::file_fingerprint::FileSetFingerprint;
use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::user_environment::{UserEnvironment, UserValue};
use crate::models::connection::ConnectionBinding;
use crate::models::transaction::TransactionOperation;
use sha2::{Digest, Sha256};
use std::fs;
use toml_edit::{Item, Table, value};

#[derive(Clone)]
pub(crate) struct ConnectionState {
    pub preferences: ProviderPreferenceStore,
    pub secrets: ProviderSecretStore,
    pub config: String,
    pub fingerprints: FileSetFingerprint,
}

impl ConnectionState {
    pub fn load(paths: &AppPaths) -> Result<Self, AppError> {
        Self::load_internal(paths, false)
    }

    pub fn load_for_restore(paths: &AppPaths) -> Result<Self, AppError> {
        Self::load_internal(paths, true)
    }

    fn load_internal(paths: &AppPaths, restoring: bool) -> Result<Self, AppError> {
        for _ in 0..3 {
            let before = fingerprints(paths)?;
            let config = match fs::read_to_string(&paths.config_file) {
                Ok(source) => source,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => return Err(error.into()),
            };
            let configs = if restoring {
                Vec::new()
            } else {
                super::config_service::list_provider_configs(
                    &super::config_service::parse_document(&config)?,
                )?
            };
            let mut preferences =
                ProviderPreferenceService::new(paths.provider_preferences_file.clone()).load()?;
            let mut secrets = ProviderSecretService::new(paths.providers_file.clone())
                .load_read_only_versioned()?
                .store;
            hydrate(&mut preferences, &mut secrets, &configs);
            let after = fingerprints(paths)?;
            if before == after {
                return Ok(Self {
                    preferences,
                    secrets,
                    config,
                    fingerprints: after,
                });
            }
        }
        Err(conflict())
    }

    pub fn resolve(&self, binding: &ConnectionBinding) -> Result<(&str, &str), AppError> {
        let profile = self
            .preferences
            .connections
            .profiles
            .get(&binding.connection_id)
            .ok_or_else(invalid_connection)?;
        let url = profile
            .base_urls
            .iter()
            .find(|entry| entry.id == binding.base_url_id)
            .ok_or_else(invalid_connection)?;
        let key = self
            .secrets
            .connection_keys
            .get(&binding.connection_id)
            .and_then(|keys| keys.iter().find(|key| key.id == binding.api_key_id))
            .ok_or_else(invalid_connection)?;
        Ok((&url.url, &key.api_key))
    }
}

pub(crate) fn fingerprints(paths: &AppPaths) -> Result<FileSetFingerprint, AppError> {
    FileSetFingerprint::from_paths(
        &paths.config_file,
        &paths.auth_file,
        &paths.providers_file,
        &paths.provider_preferences_file,
    )
}

pub(crate) fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn profile_variable(name: &str) -> String {
    format!(
        "RELAY_PROFILE_{}_API_KEY",
        digest(name.as_bytes())[..20].to_ascii_uppercase()
    )
}

pub(crate) fn render_profile(
    source: &[u8],
    name: &str,
    url: &str,
    variable: &str,
    model: Option<&str>,
) -> Result<Vec<u8>, AppError> {
    let source = std::str::from_utf8(source).map_err(|_| invalid_connection())?;
    let mut doc = super::config_service::parse_document(source)?;
    let route = format!("relay-{}", &digest(name.as_bytes())[..20]);
    doc["model_provider"] = value(&route);
    if let Some(model) = model {
        doc["model"] = value(model);
    }
    if doc.get("model_providers").is_none() {
        doc["model_providers"] = Item::Table(Table::new());
    }
    let providers = doc
        .get_mut("model_providers")
        .and_then(Item::as_table_like_mut)
        .ok_or_else(invalid_connection)?;
    if providers.get(&route).is_none() {
        providers.insert(&route, Item::Table(Table::new()));
    }
    let provider = providers
        .get_mut(&route)
        .and_then(Item::as_table_like_mut)
        .ok_or_else(invalid_connection)?;
    for (field, text) in [
        ("name", name),
        ("base_url", url),
        ("wire_api", "responses"),
        ("env_key", variable),
    ] {
        provider.insert(field, value(text));
    }
    provider.insert("requires_openai_auth", value(false));
    Ok(doc.to_string().into_bytes())
}

pub(crate) async fn persist(
    transactions: &TransactionService,
    environment: &dyn UserEnvironment,
    before: &ConnectionState,
    mut next: ConnectionState,
    expected: FileSetFingerprint,
    new_cli: &[String],
) -> Result<(), AppError> {
    if expected != before.fingerprints {
        return Err(conflict());
    }
    let paths = transactions.paths();
    let mut config = next.config.clone();
    let active = super::config_service::current_provider_id(
        &super::config_service::parse_document(&config)?,
    );
    let mut auth = FileChange::Unchanged;
    for (provider, binding) in &next.preferences.connections.global_bindings {
        let (url, key) = next.resolve(binding)?;
        let previous_binding = before.preferences.connections.global_bindings.get(provider);
        let previous = previous_binding.and_then(|binding| before.resolve(binding).ok());
        if let Some((old_url, old_key)) = previous {
            let same_reference = previous_binding == Some(binding);
            if same_reference {
                let doc = super::config_service::parse_document(&before.config)?;
                if doc["model_providers"][provider]["base_url"].as_str() != Some(old_url) {
                    return Err(conflict());
                }
            }
            if same_reference && active.as_deref() == Some(provider) && key != old_key {
                let current = super::auth_service::AuthService::new(paths.auth_file.clone())
                    .read_api_key()?;
                if current.as_deref() != Some(old_key) {
                    return Err(conflict());
                }
            }
        }
        config = super::config_service::set_provider_base_url(&config, provider, url)?;
        if active.as_deref() == Some(provider) && previous.is_none_or(|(_, old_key)| old_key != key)
        {
            auth = FileChange::Write(super::auth_service::render_auth_json(key)?);
        }
    }
    let mut profile_changes = Vec::new();
    let mut environment_changes = Vec::new();
    let bindings: Vec<_> = next
        .preferences
        .connections
        .cli_bindings
        .iter()
        .map(|(name, binding)| (name.clone(), binding.clone()))
        .collect();
    for (name, mut binding) in bindings {
        let (url, key) = next.resolve(&binding)?;
        let previous = before.preferences.connections.cli_bindings.get(&name);
        let previous_target = previous.and_then(|item| before.resolve(item).ok());
        if previous_target == Some((url, key)) && !new_cli.contains(&name) {
            let previous = previous.ok_or_else(conflict)?;
            let current_profile = read_profile(paths, &name)?;
            let variable = previous.variable.as_deref().ok_or_else(conflict)?;
            if current_profile.as_deref().map(digest) != previous.profile_sha256
                || variable != profile_variable(&name)
                || environment.system_has_value(variable)?
                || environment.user_value(variable)? != UserValue::text(key)
            {
                return Err(conflict());
            }
            continue;
        }
        let original = read_profile(paths, &name)?;
        if let Some(previous) = previous {
            if original.as_deref().map(digest) != previous.profile_sha256 {
                return Err(conflict());
            }
        } else if !new_cli.contains(&name) {
            return Err(invalid_connection());
        }
        let variable = binding
            .variable
            .clone()
            .unwrap_or_else(|| profile_variable(&name));
        if variable != profile_variable(&name) || environment.system_has_value(&variable)? {
            return Err(conflict());
        }
        let catalog = super::cli_profile_catalog::CliProfileCatalog::read(paths)?;
        if catalog
            .default_variable
            .as_deref()
            .is_some_and(|value| value.eq_ignore_ascii_case(&variable))
            || catalog.profiles.iter().any(|profile| {
                !profile.name.eq_ignore_ascii_case(&name)
                    && profile
                        .variable
                        .as_deref()
                        .is_some_and(|value| value.eq_ignore_ascii_case(&variable))
            })
        {
            return Err(conflict());
        }
        if key.is_empty()
            || key.len() > 4096
            || key.trim() != key
            || key.chars().any(char::is_control)
        {
            return Err(invalid_connection());
        }
        let current = environment.user_value(&variable)?;
        if let Some((_, old_key)) = previous_target {
            if current != UserValue::text(old_key) {
                return Err(conflict());
            }
        } else if current != UserValue::Missing {
            return Err(conflict());
        }
        let initial_model = new_cli
            .contains(&name)
            .then(|| {
                next.preferences
                    .connections
                    .model_groups
                    .get(&name)
                    .map(|group| group.initial_model.as_str())
            })
            .flatten();
        let rendered = render_profile(
            original.as_deref().unwrap_or_default(),
            &name,
            url,
            &variable,
            initial_model,
        )?;
        binding.variable = Some(variable.clone());
        binding.profile_sha256 = Some(digest(&rendered));
        environment_changes.push(EnvironmentChange {
            name: variable,
            expected: current.fingerprint(),
            replacement: UserValue::text(key),
        });
        profile_changes.push(ProfileFileChange {
            name: name.clone(),
            expected: original,
            replacement: Some(rendered),
        });
        next.preferences
            .connections
            .cli_bindings
            .insert(name, binding);
    }
    for id in next.preferences.connections.global_bindings.keys() {
        next.secrets.providers.remove(id);
        if let Some(private) = next.preferences.providers.get_mut(id) {
            private.base_urls.clear();
        }
    }
    let changes = FileChanges {
        config: if config == before.config {
            FileChange::Unchanged
        } else {
            FileChange::Write(config.into_bytes())
        },
        auth,
        providers: FileChange::Write(secrets_json(&next.secrets)?),
        preferences: FileChange::Write(preferences_json(&next.preferences)?),
    };
    transactions
        .execute_coordinated(
            CoordinatedRequest {
                files: TransactionRequest {
                    operation: TransactionOperation::UpdateProvider,
                    provider_id: None,
                    expected_files: Some(expected),
                    changes,
                },
                profiles: profile_changes,
                environment: environment_changes,
            },
            Some(environment),
            |_| Ok(()),
        )
        .await?;
    environment.notify_changed();
    Ok(())
}

fn conflict() -> AppError {
    AppError::new(
        "EXTERNAL_MODIFICATION_CONFLICT",
        "关联配置或凭据已变化，请刷新后核对再保存。",
        "connection baseline conflict",
    )
}
