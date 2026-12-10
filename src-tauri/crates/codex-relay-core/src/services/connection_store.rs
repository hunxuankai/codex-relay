use crate::error::AppError;
use crate::models::connection::{CliModelOptionsTarget, ConnectionBinding, ConnectionMetadata};
use crate::services::config_service::ProviderConfig;
use crate::services::provider_preference_service::{NamedBaseUrl, ProviderPreferenceStore};
use crate::services::provider_secret_service::{ProviderSecret, ProviderSecretStore};

pub(super) fn hydrate(
    preferences: &mut ProviderPreferenceStore,
    secrets: &mut ProviderSecretStore,
    providers: &[ProviderConfig],
) {
    for provider in providers {
        if preferences
            .connections
            .global_bindings
            .contains_key(&provider.id)
        {
            continue;
        }
        let urls = preferences
            .providers
            .get(&provider.id)
            .map(|item| item.base_urls.clone())
            .filter(|entries| !entries.is_empty())
            .unwrap_or_else(|| {
                provider
                    .base_url
                    .as_deref()
                    .and_then(|url| crate::services::config_service::normalize_base_url(url).ok())
                    .map(|url| {
                        vec![NamedBaseUrl {
                            id: "legacy-default".into(),
                            name: "默认地址".into(),
                            url,
                        }]
                    })
                    .unwrap_or_default()
            });
        let key = secrets.providers.get(&provider.id);
        if !preferences.connections.profiles.contains_key(&provider.id) {
            preferences.connections.profiles.insert(
                provider.id.clone(),
                ConnectionMetadata {
                    name: provider.name.clone().unwrap_or_else(|| provider.id.clone()),
                    base_urls: urls.clone(),
                    revision: 0,
                },
            );
            if let Some(secret) = key {
                secrets
                    .connection_keys
                    .insert(provider.id.clone(), secret.api_keys.clone());
            }
        }
        if let (Some(url), Some(secret)) = (
            urls.iter()
                .find(|entry| Some(entry.url.as_str()) == provider.base_url.as_deref()),
            key,
        ) {
            preferences.connections.global_bindings.insert(
                provider.id.clone(),
                ConnectionBinding {
                    connection_id: provider.id.clone(),
                    base_url_id: url.id.clone(),
                    api_key_id: secret.selected_api_key_id.clone(),
                    auth_mode: None,
                    variable: None,
                    profile_sha256: None,
                },
            );
        }
    }
}

pub(super) fn project(
    preferences: &mut ProviderPreferenceStore,
    secrets: &mut ProviderSecretStore,
) -> Result<(), AppError> {
    for (provider, binding) in &preferences.connections.global_bindings {
        let profile = preferences
            .connections
            .profiles
            .get(&binding.connection_id)
            .ok_or_else(invalid_connection)?;
        let keys = secrets
            .connection_keys
            .get(&binding.connection_id)
            .ok_or_else(invalid_connection)?;
        if let Some(private) = preferences.providers.get_mut(provider) {
            private.base_urls = profile.base_urls.clone();
        }
        secrets.providers.insert(
            provider.clone(),
            ProviderSecret::from_named_api_keys(keys.clone(), &binding.api_key_id)?,
        );
        secrets.projected_providers.insert(provider.clone());
    }
    Ok(())
}

pub(super) fn invalid_connection() -> AppError {
    AppError::new(
        "INVALID_CONNECTION_REFERENCE",
        "连接档案或引用已变化，请刷新后重新选择。",
        "invalid connection reference",
    )
}

pub(super) fn validate_metadata(
    catalog: &crate::models::connection::ConnectionCatalog,
) -> Result<(), AppError> {
    for (name, binding) in &catalog.cli_bindings {
        if !super::cli_profile_catalog::valid_profile_name(name) || binding.auth_mode.is_none() {
            return Err(invalid_connection());
        }
        if binding.auth_mode == Some(crate::models::cli_profile::ProfileAuthMode::BearerToken)
            && binding.variable.is_some()
        {
            return Err(invalid_connection());
        }
        if binding.auth_mode == Some(crate::models::cli_profile::ProfileAuthMode::EnvKey)
            && binding
                .variable
                .as_ref()
                .is_none_or(|variable| !super::cli_profile_catalog::valid_variable_name(variable))
        {
            return Err(invalid_connection());
        }
    }
    for (id, profile) in &catalog.profiles {
        crate::services::config_service::validate_provider_id(id)?;
        if profile.name.trim().is_empty() || profile.name.len() > 100 {
            return Err(invalid_connection());
        }
        if !profile.base_urls.is_empty() {
            crate::services::provider_preference_service::normalize_named_base_urls(
                profile.base_urls.clone(),
            )?;
        }
    }
    for options in &catalog.model_options {
        match &options.target {
            CliModelOptionsTarget::ConnectionKey {
                connection_id,
                base_url_id,
                api_key_id,
            } => {
                if !super::config_service::validate_provider_id(connection_id)
                    .is_ok_and(|id| id == *connection_id)
                    || [base_url_id, api_key_id].into_iter().any(|id| {
                        id.is_empty() || id.len() > 240 || id.chars().any(char::is_control)
                    })
                {
                    return Err(invalid_connection());
                }
            }
            CliModelOptionsTarget::Profile { profile_name } => {
                if !super::cli_profile_catalog::valid_profile_name(profile_name) {
                    return Err(invalid_connection());
                }
            }
        }
    }
    for binding in catalog
        .global_bindings
        .values()
        .chain(catalog.cli_bindings.values())
    {
        let profile = catalog
            .profiles
            .get(&binding.connection_id)
            .ok_or_else(invalid_connection)?;
        if !profile
            .base_urls
            .iter()
            .any(|url| url.id == binding.base_url_id)
        {
            return Err(invalid_connection());
        }
    }
    Ok(())
}
