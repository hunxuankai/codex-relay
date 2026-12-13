use crate::infrastructure::file_fingerprint::FileSetFingerprint;
use crate::models::provider::ProviderApiKeySummary;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProfileAuthMode {
    EnvKey,
    #[default]
    BearerToken,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProfileProblem {
    InvalidConfiguration,
    MissingProvider,
    MissingEnvironmentVariable,
    UnsupportedAuthentication,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProfileModelSource {
    Profile,
    Default,
    Unset,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VariablePresence {
    Set,
    NotDetected,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyRestriction {
    ConnectionManaged,
    SharedVariable,
    SystemVariable,
    NotDedicated,
    UnsupportedValue,
    EnvironmentUnavailable,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileKeyStatus {
    pub auth_mode: ProfileAuthMode,
    pub presence: VariablePresence,
    pub matched_key_name: Option<String>,
    pub inherited: bool,
    pub shadowed_token: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<VariablePresence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay_process: Option<VariablePresence>,
    pub matched_user_key_name: Option<String>,
    pub restriction: Option<KeyRestriction>,
    pub shared_with: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliProfile {
    pub name: String,
    pub command: Option<String>,
    pub model: Option<String>,
    pub model_source: ProfileModelSource,
    pub reasoning_effort: Option<String>,
    pub reasoning_effort_source: ProfileModelSource,
    pub reasoning_effort_options: Vec<String>,
    pub provider_id: Option<String>,
    pub host: Option<String>,
    pub variable: Option<String>,
    pub inherits_default: bool,
    pub problem: Option<ProfileProblem>,
    pub key_status: Option<ProfileKeyStatus>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliProfileList {
    pub codex_home: String,
    pub profiles: Vec<CliProfile>,
    pub group_order: Vec<String>,
    pub fingerprints: FileSetFingerprint,
    pub pending_write: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReorderCliProfilesInput {
    #[serde(default)]
    pub profile_names: Option<Vec<String>>,
    #[serde(default)]
    pub group_order: Option<Vec<String>>,
    pub expected_files: FileSetFingerprint,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileKeyEdit {
    pub auth_mode: ProfileAuthMode,
    pub current_auth_mode: ProfileAuthMode,
    pub can_keep_current_key: bool,
    pub creates_local_provider: bool,
    pub isolates_variable: bool,
    pub profile_name: String,
    pub provider_id: String,
    pub host: Option<String>,
    pub variable: String,
    pub token: String,
    pub replaces_value: bool,
    pub relay_process_has_value: bool,
    pub provider_keys: Vec<ProviderApiKeySummary>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveProfileKeyInput {
    pub profile_name: String,
    pub token: String,
    pub new_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyProfileProviderKeyInput {
    pub profile_name: String,
    pub token: String,
    pub api_key_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileKeySaved {
    pub auth_mode: ProfileAuthMode,
    pub windows_notified: bool,
}
