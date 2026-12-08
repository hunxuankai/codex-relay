use crate::models::connection::SavedModelGroup;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelGroupChoice {
    pub group_id: String,
    pub profile_name: String,
    pub key_id: String,
    pub model: String,
    #[serde(default)]
    pub reuse_existing: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrepareModelGroupsInput {
    pub batch_id: String,
    pub choices: Vec<ModelGroupChoice>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelGroupPlan {
    pub id: String,
    pub profile_names: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedModelGroupState {
    #[serde(flatten)]
    pub group: SavedModelGroup,
    pub stale: bool,
    pub key_name: Option<String>,
}
