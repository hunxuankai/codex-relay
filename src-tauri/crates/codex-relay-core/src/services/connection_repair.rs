use super::cli_profile_catalog::CliProfileCatalog;
use super::connection_reference::{conflict, get_binding};
use super::connection_service::ConnectionService;
use super::connection_state::{ConnectionState, ProfileRenderOptions, digest, render_profile};
use super::connection_store::invalid_connection;
use super::transaction_service::coordinated::{
    CoordinatedRequest, EnvironmentChange, ProfileFileChange, read_profile,
};
use super::transaction_service::{FileChange, FileChanges, TransactionRequest};
use crate::error::AppError;
use crate::infrastructure::user_environment::UserValue;
use crate::models::cli_profile::ProfileAuthMode;
use crate::models::connection::*;
use crate::models::transaction::TransactionOperation;

impl ConnectionService {
    pub async fn rebind_reference(
        &self,
        input: RebindConnectionReferenceInput,
    ) -> Result<ConnectionList, AppError> {
        let baseline = self.take_reference_repair(&input.repair_token)?;
        if !matches!(
            baseline.status,
            ConnectionReferenceStatus::Matched | ConnectionReferenceStatus::Modified
        ) {
            return Err(invalid_connection());
        }
        self.verify_reference_baseline(&baseline)?;
        let paths = self.providers.paths();
        let before = ConnectionState::load(paths)?;
        let mut next = before.clone();
        let mut binding = ConnectionBinding {
            connection_id: input.connection_id,
            base_url_id: input.base_url_id,
            api_key_id: input.api_key_id,
            auth_mode: None,
            variable: None,
            profile_sha256: None,
        };
        let (url, key) = before.resolve(&binding)?;
        let mut config = FileChange::Unchanged;
        let mut auth = FileChange::Unchanged;
        let mut profiles = Vec::new();
        let mut environment = Vec::new();
        let mut catalog_baseline = None;
        match baseline.scope {
            ConnectionReferenceScope::Global => {
                let rendered = super::config_service::set_provider_base_url(
                    &before.config,
                    &baseline.target,
                    url,
                )?;
                if rendered != before.config {
                    config = FileChange::Write(rendered.into_bytes());
                }
                if super::config_service::current_provider_id(
                    &super::config_service::parse_document(&before.config)?,
                )
                .as_deref()
                    == Some(&baseline.target)
                    && super::auth_service::AuthService::new(paths.auth_file.clone())
                        .read_api_key()?
                        .as_deref()
                        != Some(key)
                {
                    auth = FileChange::Write(super::auth_service::render_auth_json(key)?);
                }
                next.preferences
                    .connections
                    .global_bindings
                    .insert(baseline.target.clone(), binding.clone());
            }
            ConnectionReferenceScope::Cli => {
                let original = read_profile(paths, &baseline.target)?.ok_or_else(conflict)?;
                let catalog = CliProfileCatalog::read(paths)?;
                catalog_baseline = Some(catalog.fingerprint);
                let profile = catalog
                    .profiles
                    .iter()
                    .find(|profile| profile.name == baseline.target && profile.problem.is_none())
                    .ok_or_else(invalid_connection)?;
                let mode = input
                    .auth_mode
                    .or(profile.auth_mode)
                    .ok_or_else(invalid_connection)?;
                if !super::profile_auth::valid_key(key) {
                    return Err(invalid_connection());
                }
                let variable = if mode == ProfileAuthMode::EnvKey {
                    super::profile_auth::available_variable(
                        &catalog,
                        &*self.environment,
                        &baseline.target,
                        Some(key),
                    )?
                } else {
                    String::new()
                };
                if mode == ProfileAuthMode::EnvKey {
                    let current = self.environment.user_value(&variable)?;
                    if current != UserValue::text(key) {
                        environment.push(EnvironmentChange {
                            name: variable.clone(),
                            expected: current.fingerprint(),
                            replacement: UserValue::text(key),
                        });
                    }
                }
                binding.auth_mode = Some(mode);
                binding.variable = (mode == ProfileAuthMode::EnvKey).then_some(variable.clone());
                let runtime_matches = !profile.provider_defined_in_base
                    && super::connection_state::binding_config_matches(
                        &catalog,
                        &baseline.target,
                        &binding,
                        key,
                    )
                    && profile
                        .effective_provider
                        .as_ref()
                        .and_then(|provider| provider.get("base_url"))
                        .and_then(toml_edit::Item::as_str)
                        == Some(url);
                let rendered = if runtime_matches {
                    original.clone()
                } else {
                    render_profile(
                        &original,
                        &baseline.target,
                        url,
                        &variable,
                        key,
                        ProfileRenderOptions {
                            auth_mode: mode,
                            model: None,
                            base_provider_ids: &catalog.base_provider_ids,
                            owned: std::str::from_utf8(&original)
                                .ok()
                                .and_then(|source| {
                                    super::config_service::parse_document(source).ok()
                                })
                                .is_some_and(|doc| {
                                    doc.get("model_provider")
                                        .and_then(toml_edit::Item::as_str)
                                        .is_some()
                                }),
                            provider_template: profile.effective_provider.clone(),
                        },
                    )?
                };
                binding.profile_sha256 = Some(digest(&rendered));
                profiles.push(ProfileFileChange {
                    name: baseline.target.clone(),
                    expected: Some(original),
                    replacement: Some(rendered),
                });
                next.preferences
                    .connections
                    .cli_bindings
                    .insert(baseline.target.clone(), binding.clone());
            }
        }
        // 兼容补全的档案和 Key 必须成对保存，已绑定 Provider 不持久化重复凭据。
        for id in next.preferences.connections.global_bindings.keys() {
            next.secrets.providers.remove(id);
            if let Some(private) = next.preferences.providers.get_mut(id) {
                private.base_urls.clear();
            }
        }
        let environment_changed = !environment.is_empty();
        self.providers
            .transaction_service
            .execute_coordinated_with_preflight(
                CoordinatedRequest {
                    files: TransactionRequest {
                        operation: TransactionOperation::UpdateProvider,
                        provider_id: None,
                        expected_files: Some(baseline.files.clone()),
                        changes: FileChanges {
                            config,
                            auth,
                            providers: FileChange::Write(
                                super::provider_secret_service::serialize_store(&next.secrets)?,
                            ),
                            preferences: FileChange::Write(
                                super::provider_preference_service::serialize_store(
                                    &next.preferences,
                                )?,
                            ),
                        },
                    },
                    profiles,
                    environment,
                },
                Some(&*self.environment),
                || {
                    self.verify_reference_baseline(&baseline)?;
                    if let Some(expected) = catalog_baseline
                        && CliProfileCatalog::read(paths)?.fingerprint != expected
                    {
                        return Err(conflict());
                    }
                    Ok(())
                },
                |paths| {
                    let latest = ConnectionState::load(paths)?;
                    if get_binding(&latest, baseline.scope, &baseline.target) != Some(&binding) {
                        return Err(conflict());
                    }
                    match baseline.scope {
                        ConnectionReferenceScope::Global => {
                            let doc = super::config_service::parse_document(&latest.config)?;
                            if doc
                                .get("model_providers")
                                .and_then(|providers| providers.get(&baseline.target))
                                .and_then(|provider| provider.get("base_url"))
                                .and_then(toml_edit::Item::as_str)
                                != Some(url)
                            {
                                return Err(conflict());
                            }
                            if super::config_service::current_provider_id(&doc).as_deref()
                                == Some(&baseline.target)
                                && super::auth_service::AuthService::new(paths.auth_file.clone())
                                    .read_api_key()?
                                    .as_deref()
                                    != Some(key)
                            {
                                return Err(conflict());
                            }
                        }
                        ConnectionReferenceScope::Cli => {
                            let catalog = CliProfileCatalog::read(paths)?;
                            if !super::connection_state::binding_config_matches(
                                &catalog,
                                &baseline.target,
                                &binding,
                                key,
                            ) || read_profile(paths, &baseline.target)?
                                .as_deref()
                                .map(digest)
                                != binding.profile_sha256
                                || (!environment_changed
                                    && binding.auth_mode == Some(ProfileAuthMode::EnvKey)
                                    && binding.variable.as_deref().is_none_or(|variable| {
                                        !self
                                            .environment
                                            .user_value(variable)
                                            .is_ok_and(|value| value == UserValue::text(key))
                                            || !self
                                                .environment
                                                .system_has_value(variable)
                                                .is_ok_and(|present| !present)
                                    }))
                                || catalog
                                    .profiles
                                    .iter()
                                    .find(|profile| profile.name == baseline.target)
                                    .and_then(|profile| profile.effective_provider.as_ref())
                                    .and_then(|provider| provider.get("base_url"))
                                    .and_then(toml_edit::Item::as_str)
                                    != Some(url)
                            {
                                return Err(conflict());
                            }
                        }
                    }
                    Ok(())
                },
            )
            .await?;
        if environment_changed {
            let _ = self.environment.notify_changed();
        }
        self.list()
    }
}
