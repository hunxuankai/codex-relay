use super::cli_profile_catalog::{CliProfileCatalog, ProfileConfig};
use super::config_service::set_value_preserving_decor;
use crate::error::AppError;
use crate::infrastructure::user_environment::{UserEnvironment, UserValue};
use crate::models::cli_profile::ProfileAuthMode;
use toml_edit::{DocumentMut, Item, Table, value};

pub(super) fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 4096 && key.trim() == key && !key.chars().any(char::is_control)
}

pub(super) fn is_dedicated_variable(profile_name: &str, variable: &str) -> bool {
    let base = super::connection_state::profile_variable(profile_name);
    if variable == base {
        return true;
    }
    variable
        .strip_prefix(base.trim_end_matches("_API_KEY"))
        .and_then(|tail| tail.strip_prefix('_'))
        .and_then(|tail| tail.strip_suffix("_API_KEY"))
        .is_some_and(|suffix| {
            suffix.len() == 8
                && suffix
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_lowercase())
        })
}

pub(super) fn available_variable(
    catalog: &CliProfileCatalog,
    environment: &dyn UserEnvironment,
    name: &str,
    key: Option<&str>,
) -> Result<String, AppError> {
    let base = super::connection_state::profile_variable(name);
    for attempt in 0..8 {
        let candidate = if attempt == 0 {
            base.clone()
        } else {
            format!(
                "{}_{}_API_KEY",
                base.trim_end_matches("_API_KEY"),
                uuid::Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase()
            )
        };
        if environment.system_has_value(&candidate)?
            || catalog
                .default_variable
                .as_ref()
                .is_some_and(|variable| variable.eq_ignore_ascii_case(&candidate))
            || catalog.profiles.iter().any(|profile| {
                profile.name != name
                    && profile
                        .variable
                        .as_ref()
                        .is_some_and(|variable| variable.eq_ignore_ascii_case(&candidate))
            })
        {
            continue;
        }
        let current = environment.user_value(&candidate)?;
        if current == UserValue::Missing || key.is_some_and(|key| current == UserValue::text(key)) {
            return Ok(candidate);
        }
    }
    Err(invalid_auth())
}

pub(super) fn needs_local_provider(profile: &ProfileConfig, mode: ProfileAuthMode) -> bool {
    match mode {
        ProfileAuthMode::BearerToken => profile.base_has_env,
        ProfileAuthMode::EnvKey => profile.base_has_token,
    }
}

pub(super) fn render(
    source: &[u8],
    catalog: &CliProfileCatalog,
    profile: &ProfileConfig,
    mode: ProfileAuthMode,
    variable: &str,
    key: &str,
) -> Result<Vec<u8>, AppError> {
    let mut document: DocumentMut = std::str::from_utf8(source)
        .ok()
        .and_then(|text| text.parse().ok())
        .ok_or_else(invalid_auth)?;
    let mut provider_id = profile.provider_id.clone().ok_or_else(invalid_auth)?;
    if needs_local_provider(profile, mode) {
        let providers = document
            .get("model_providers")
            .and_then(Item::as_table_like);
        loop {
            let candidate = format!("relay-auth-{}", uuid::Uuid::new_v4().simple());
            if !catalog.base_provider_ids.contains(&candidate)
                && providers.is_none_or(|table| table.get(&candidate).is_none())
            {
                provider_id = candidate;
                break;
            }
        }
        set_value_preserving_decor(
            document.as_table_mut(),
            "model_provider",
            value(&provider_id),
        );
    }
    if document.get("model_providers").is_none() {
        document["model_providers"] = Item::Table(Table::new());
    }
    let providers = document["model_providers"]
        .as_table_like_mut()
        .ok_or_else(invalid_auth)?;
    if providers.get(&provider_id).is_none() {
        let item = if needs_local_provider(profile, mode) {
            profile
                .effective_provider
                .clone()
                .ok_or_else(invalid_auth)?
        } else {
            Item::Table(Table::new())
        };
        providers.insert(&provider_id, item);
    }
    let provider = providers
        .get_mut(&provider_id)
        .and_then(Item::as_table_like_mut)
        .ok_or_else(invalid_auth)?;
    match mode {
        ProfileAuthMode::EnvKey => {
            provider.remove("experimental_bearer_token");
            set_value_preserving_decor(provider, "env_key", value(variable));
        }
        ProfileAuthMode::BearerToken => {
            provider.remove("env_key");
            set_value_preserving_decor(provider, "experimental_bearer_token", value(key));
        }
    }
    Ok(document.to_string().into_bytes())
}

pub(super) fn invalid_auth() -> AppError {
    AppError::new(
        "INVALID_PROFILE_AUTHENTICATION",
        "无法确定 Profile 的认证配置，请刷新后核对。",
        "invalid profile authentication",
    )
}
