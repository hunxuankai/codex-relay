use crate::infrastructure::file_fingerprint::FileSetFingerprint;
use crate::models::provider::{ProviderApiKeySummary, ProviderBaseUrlSummary};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const MAX_CLI_MODEL_OPTIONS: usize = 10_000;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionMetadata {
    pub name: String,
    pub base_urls: Vec<crate::services::provider_preference_service::NamedBaseUrl>,
    #[serde(default)]
    pub revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionBinding {
    pub connection_id: String,
    pub base_url_id: String,
    pub api_key_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_mode: Option<crate::models::cli_profile::ProfileAuthMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_sha256: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCatalog {
    pub profiles: BTreeMap<String, ConnectionMetadata>,
    pub global_bindings: BTreeMap<String, ConnectionBinding>,
    pub cli_bindings: BTreeMap<String, ConnectionBinding>,
    #[serde(default)]
    pub model_groups: BTreeMap<String, SavedModelGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_options: Vec<SavedCliModelOptions>,
}

impl ConnectionCatalog {
    pub(crate) fn remove_connection_models(&mut self, connection_id: &str) {
        self.model_groups
            .retain(|_, group| group.connection_id != connection_id);
        self.model_options.retain(|options| {
            !matches!(
                &options.target, CliModelOptionsTarget::ConnectionKey { connection_id: owner, .. }
                    if owner == connection_id
            )
        });
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
            && self.global_bindings.is_empty()
            && self.cli_bindings.is_empty()
            && self.model_groups.is_empty()
            && self.model_options.is_empty()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionProfileSummary {
    pub id: String,
    pub name: String,
    pub base_urls: Vec<ProviderBaseUrlSummary>,
    pub api_keys: Vec<ProviderApiKeySummary>,
    pub revision: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionList {
    pub profiles: Vec<ConnectionProfileSummary>,
    pub global_bindings: BTreeMap<String, ConnectionBinding>,
    pub cli_bindings: BTreeMap<String, ConnectionBinding>,
    pub model_options: Vec<SavedCliModelOptions>,
    pub fingerprints: FileSetFingerprint,
    pub reference_states: Vec<ConnectionReferenceState>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionReferenceScope {
    Global,
    Cli,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionReferenceStatus {
    Matched,
    MissingTarget,
    Modified,
    Unavailable,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionReferenceState {
    pub scope: ConnectionReferenceScope,
    pub target: String,
    pub connection_id: String,
    pub target_name: Option<String>,
    pub status: ConnectionReferenceStatus,
    pub reasons: Vec<String>,
    pub actual_auth_mode: Option<crate::models::cli_profile::ProfileAuthMode>,
    pub observation: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrepareConnectionReferenceRepairInput {
    pub scope: ConnectionReferenceScope,
    pub target: String,
    pub observation: String,
    pub expected_files: FileSetFingerprint,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionReferenceRepair {
    pub repair_token: String,
    pub reference: ConnectionReferenceState,
    pub can_clear: bool,
    pub can_rebind: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RebindConnectionReferenceInput {
    pub repair_token: String,
    pub connection_id: String,
    pub base_url_id: String,
    pub api_key_id: String,
    pub auth_mode: Option<crate::models::cli_profile::ProfileAuthMode>,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum CliModelOptionsTarget {
    ConnectionKey {
        connection_id: String,
        base_url_id: String,
        api_key_id: String,
    },
    Profile {
        profile_name: String,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCliModelOptions {
    pub target: CliModelOptionsTarget,
    #[serde(default)]
    pub manual_models: Vec<String>,
    #[serde(default)]
    pub fetched_models: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedModelGroup {
    pub profile_name: String,
    pub connection_id: String,
    pub base_url_id: String,
    pub key_ids: Vec<String>,
    pub models: Vec<String>,
    pub revision: u64,
    pub fetched_at: String,
    pub initial_model: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CliModelOptionsAction {
    Add,
    Remove,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateCliProfileModelOptionsInput {
    pub profile_name: String,
    pub model_id: String,
    pub action: CliModelOptionsAction,
    pub expected_files: FileSetFingerprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FetchCliProfileModelsInput {
    pub profile_name: String,
    #[serde(default)]
    pub use_proxy: bool,
    pub expected_files: FileSetFingerprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyCliProfileModelInput {
    pub profile_name: String,
    pub model_id: String,
    pub expected_files: FileSetFingerprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyCliProfileReasoningEffortInput {
    pub profile_name: String,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    pub expected_files: FileSetFingerprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateConnectionInput {
    pub name: String,
    pub base_url_name: String,
    pub base_url: String,
    pub api_key_name: String,
    pub api_key: String,
    pub expected_files: FileSetFingerprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BindConnectionInput {
    #[serde(default)]
    pub auth_mode: Option<crate::models::cli_profile::ProfileAuthMode>,
    pub target: String,
    pub connection_id: String,
    pub base_url_id: String,
    pub api_key_id: String,
    pub expected_files: FileSetFingerprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveConnectionUrlsInput {
    pub connection_id: String,
    pub name: String,
    pub entries: Vec<crate::models::provider::ProviderBaseUrlDraft>,
    pub expected_files: FileSetFingerprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveConnectionKeysInput {
    pub connection_id: String,
    pub entries: Vec<crate::models::provider::ProviderApiKeyDraft>,
    pub expected_files: FileSetFingerprint,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateCliProfileEntry {
    pub profile_name: String,
    pub api_key_id: String,
    #[serde(default)]
    pub auth_mode: Option<crate::models::cli_profile::ProfileAuthMode>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub overwrite_existing: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateCliProfilesInput {
    pub connection_id: String,
    pub base_url_id: String,
    pub entries: Vec<CreateCliProfileEntry>,
    pub expected_files: FileSetFingerprint,
}
