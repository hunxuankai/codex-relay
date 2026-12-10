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
use crate::models::cli_profile::ProfileAuthMode;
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

struct ProfileRenderOptions<'a> {
    auth_mode: ProfileAuthMode,
    model: Option<&'a str>,
    base_provider_ids: &'a [String],
    owned: bool,
    provider_template: Option<Item>,
}

fn render_profile(
    source: &[u8],
    name: &str,
    url: &str,
    variable: &str,
    key: &str,
    options: ProfileRenderOptions<'_>,
) -> Result<Vec<u8>, AppError> {
    let source = std::str::from_utf8(source).map_err(|_| invalid_connection())?;
    let mut doc = super::config_service::parse_document(source)?;
    let mut route = if options.owned {
        doc.get("model_provider")
            .and_then(Item::as_str)
            .ok_or_else(conflict)?
            .to_owned()
    } else {
        format!("relay-{}", &digest(name.as_bytes())[..20])
    };
    let existing = doc.get("model_providers").and_then(Item::as_table_like);
    if options.base_provider_ids.contains(&route)
        || (!options.owned && existing.is_some_and(|table| table.get(&route).is_some()))
    {
        loop {
            let candidate = format!("relay-{}", uuid::Uuid::new_v4().simple());
            if !options.base_provider_ids.contains(&candidate)
                && existing.is_none_or(|table| table.get(&candidate).is_none())
            {
                route = candidate;
                break;
            }
        }
    }
    doc["model_provider"] = value(&route);
    if let Some(model) = options.model {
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
        providers.insert(
            &route,
            options
                .provider_template
                .unwrap_or_else(|| Item::Table(Table::new())),
        );
    }
    let provider = providers
        .get_mut(&route)
        .and_then(Item::as_table_like_mut)
        .ok_or_else(invalid_connection)?;
    for (field, text) in [("name", name), ("base_url", url), ("wire_api", "responses")] {
        provider.insert(field, value(text));
    }
    provider.insert("requires_openai_auth", value(false));
    match options.auth_mode {
        ProfileAuthMode::EnvKey => {
            provider.remove("experimental_bearer_token");
            provider.insert("env_key", value(variable));
        }
        ProfileAuthMode::BearerToken => {
            provider.remove("env_key");
            provider.insert("experimental_bearer_token", value(key));
        }
    }
    Ok(doc.to_string().into_bytes())
}

pub(crate) struct PersistTargets<'a> {
    pub new_cli: &'a [String],
    pub global_target: Option<&'a str>,
    pub explicit_models: &'a std::collections::BTreeMap<String, String>,
}

pub(crate) async fn persist(
    transactions: &TransactionService,
    environment: &dyn UserEnvironment,
    before: &ConnectionState,
    mut next: ConnectionState,
    expected: FileSetFingerprint,
    targets: PersistTargets<'_>,
) -> Result<(), AppError> {
    let PersistTargets {
        new_cli,
        global_target,
        explicit_models,
    } = targets;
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
        // 无关档案操作不接管既有路由，外部漂移只阻止实际需要同步的引用。
        if previous_binding == Some(binding)
            && previous == Some((url, key))
            && global_target != Some(provider.as_str())
        {
            continue;
        }
        if let Some((old_url, old_key)) = previous {
            let same_reference = previous_binding == Some(binding);
            if same_reference {
                let doc = super::config_service::parse_document(&before.config)?;
                let current_url = doc
                    .get("model_providers")
                    .and_then(|providers| providers.get(provider))
                    .and_then(|provider| provider.get("base_url"))
                    .and_then(Item::as_str);
                if current_url != Some(old_url) {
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
        let auth_mode = binding.auth_mode.ok_or_else(invalid_connection)?;
        if previous_target == Some((url, key))
            && previous == Some(&binding)
            && !new_cli.contains(&name)
        {
            continue;
        }
        let original = read_profile(paths, &name)?;
        // 显式新建目标且磁盘上文件已不存在时，忽略指向已删除文件的悬空旧绑定，按全新 Profile 创建。
        let recreating_missing = original.is_none() && new_cli.contains(&name);
        let active_previous = (!recreating_missing).then_some(previous).flatten();
        if let Some(previous) = active_previous {
            if original.as_deref().map(digest) != previous.profile_sha256 {
                return Err(conflict());
            }
            if let Some((_, old_key)) = previous_target
                && previous.auth_mode == Some(ProfileAuthMode::EnvKey)
                && !binding_intact(paths, environment, &name, previous, old_key)?
            {
                return Err(conflict());
            }
        } else if !new_cli.contains(&name) {
            return Err(invalid_connection());
        }
        if !super::profile_auth::valid_key(key) {
            return Err(invalid_connection());
        }
        let (variable, current) = if auth_mode == ProfileAuthMode::EnvKey {
            let catalog = super::cli_profile_catalog::CliProfileCatalog::read(paths)?;
            let variable = match binding.variable.clone() {
                Some(variable) => variable,
                None => super::profile_auth::available_variable(
                    &catalog,
                    environment,
                    &name,
                    Some(key),
                )?,
            };
            if !super::profile_auth::is_dedicated_variable(&name, &variable)
                || environment.system_has_value(&variable)?
            {
                return Err(conflict());
            }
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
            let current = environment.user_value(&variable)?;
            if active_previous
                .is_some_and(|previous| previous.auth_mode == Some(ProfileAuthMode::EnvKey))
            {
                if let Some((_, old_key)) = previous_target
                    && current != UserValue::text(old_key)
                {
                    return Err(conflict());
                }
            } else if current != UserValue::Missing && current != UserValue::text(key) {
                return Err(conflict());
            }
            (variable, current)
        } else {
            (String::new(), UserValue::Missing)
        };
        let initial_model = explicit_models.get(&name).map(String::as_str).or_else(|| {
            (new_cli.contains(&name)
                && (active_previous.is_none()
                    || before.preferences.connections.model_groups.get(&name)
                        != next.preferences.connections.model_groups.get(&name)))
            .then(|| {
                next.preferences
                    .connections
                    .model_groups
                    .get(&name)
                    .map(|group| group.initial_model.as_str())
            })
            .flatten()
        });
        let catalog = super::cli_profile_catalog::CliProfileCatalog::read(paths)?;
        let rendered = render_profile(
            original.as_deref().unwrap_or_default(),
            &name,
            url,
            &variable,
            key,
            ProfileRenderOptions {
                auth_mode,
                model: initial_model,
                base_provider_ids: &catalog.base_provider_ids,
                owned: active_previous.is_some(),
                provider_template: active_previous.and_then(|_| {
                    catalog
                        .profiles
                        .iter()
                        .find(|profile| profile.name == name)
                        .and_then(|profile| profile.effective_provider.clone())
                }),
            },
        )?;
        binding.variable = (auth_mode == ProfileAuthMode::EnvKey).then(|| variable.clone());
        binding.profile_sha256 = Some(digest(&rendered));
        if auth_mode == ProfileAuthMode::EnvKey {
            environment_changes.push(EnvironmentChange {
                name: variable,
                expected: current.fingerprint(),
                replacement: UserValue::text(key),
            });
        }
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
    let environment_changed = !environment_changes.is_empty();
    let updated_cli: Vec<_> = profile_changes
        .iter()
        .map(|change| change.name.clone())
        .collect();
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
            |paths| {
                if updated_cli.is_empty() {
                    return Ok(());
                }
                let catalog = super::cli_profile_catalog::CliProfileCatalog::read(paths)?;
                for name in &updated_cli {
                    let binding = next
                        .preferences
                        .connections
                        .cli_bindings
                        .get(name)
                        .ok_or_else(invalid_connection)?;
                    let (_, key) = next.resolve(binding)?;
                    if !binding_config_matches(&catalog, name, binding, key) {
                        return Err(conflict());
                    }
                }
                Ok(())
            },
        )
        .await?;
    if environment_changed {
        environment.notify_changed();
    }
    Ok(())
}

fn conflict() -> AppError {
    AppError::new(
        "EXTERNAL_MODIFICATION_CONFLICT",
        "关联配置或凭据已变化，请刷新后核对再保存。",
        "connection baseline conflict",
    )
}

pub(super) fn binding_config_matches(
    catalog: &super::cli_profile_catalog::CliProfileCatalog,
    name: &str,
    binding: &ConnectionBinding,
    key: &str,
) -> bool {
    catalog
        .profiles
        .iter()
        .find(|profile| profile.name == name)
        .is_some_and(|profile| {
            profile.problem.is_none()
                && profile.auth_mode == binding.auth_mode
                && match binding.auth_mode {
                    Some(ProfileAuthMode::BearerToken) => {
                        binding.variable.is_none()
                            && profile
                                .bearer_token
                                .as_ref()
                                .is_some_and(|token| token.as_str() == key)
                    }
                    Some(ProfileAuthMode::EnvKey) => {
                        profile.variable == binding.variable && binding.variable.is_some()
                    }
                    None => false,
                }
        })
}

pub(crate) fn binding_intact(
    paths: &AppPaths,
    environment: &dyn UserEnvironment,
    name: &str,
    binding: &ConnectionBinding,
    key: &str,
) -> Result<bool, AppError> {
    if read_profile(paths, name)?.as_deref().map(digest) != binding.profile_sha256 {
        return Ok(false);
    }
    let catalog = super::cli_profile_catalog::CliProfileCatalog::read(paths)?;
    if !binding_config_matches(&catalog, name, binding, key) {
        return Ok(false);
    }
    match binding.auth_mode {
        Some(ProfileAuthMode::BearerToken) => Ok(true),
        Some(ProfileAuthMode::EnvKey) => {
            let variable = binding.variable.as_deref().ok_or_else(invalid_connection)?;
            Ok(super::profile_auth::is_dedicated_variable(name, variable)
                && !environment.system_has_value(variable)?
                && environment.user_value(variable)? == UserValue::text(key))
        }
        None => Ok(false),
    }
}
