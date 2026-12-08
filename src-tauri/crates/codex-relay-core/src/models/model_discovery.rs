use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelResultStatus {
    Pending,
    Running,
    Success,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelKeyResult {
    pub key_id: String,
    pub key_name: String,
    pub status: ModelResultStatus,
    pub models: Vec<String>,
    pub message: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelGroup {
    pub id: String,
    pub key_ids: Vec<String>,
    pub models: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDiscoveryBatch {
    pub id: String,
    pub connection_id: String,
    pub base_url_id: String,
    pub revision: u64,
    pub fetched_at: String,
    pub running: bool,
    pub stale: bool,
    pub results: Vec<ModelKeyResult>,
    pub groups: Vec<ModelGroup>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartModelDiscoveryInput {
    pub connection_id: String,
    pub base_url_id: String,
    #[serde(default)]
    pub use_proxy: bool,
    #[serde(default)]
    pub retry_batch_id: Option<String>,
}
