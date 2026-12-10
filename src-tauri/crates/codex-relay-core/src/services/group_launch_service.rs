use super::connection_state::{ConnectionState, digest};
use super::connection_store::invalid_connection;
use super::model_discovery_service::ModelDiscoveryService;
use super::transaction_service::coordinated::read_profile;
use crate::error::AppError;
use crate::infrastructure::model_http::valid_model_id;
use crate::models::connection::{ConnectionBinding, SavedModelGroup};
use crate::models::model_groups::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct GroupLaunchService {
    discovery: ModelDiscoveryService,
    plans: Arc<Mutex<BTreeMap<String, PendingPlan>>>,
}

struct PendingPlan {
    opened: Instant,
    batch_id: String,
    choices: Vec<ModelGroupChoice>,
    before: crate::infrastructure::file_fingerprint::FileSetFingerprint,
    profiles: BTreeMap<String, Option<Vec<u8>>>,
}

impl GroupLaunchService {
    pub fn new(discovery: ModelDiscoveryService) -> Self {
        Self {
            discovery,
            plans: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    pub fn prepare(&self, input: PrepareModelGroupsInput) -> Result<ModelGroupPlan, AppError> {
        let batch = self.discovery.verified_batch(&input.batch_id)?;
        let before = ConnectionState::load(self.discovery.connections.providers.paths())?;
        if input.choices.is_empty() {
            return Err(invalid_connection());
        }
        let mut names = BTreeSet::new();
        let mut group_keys = BTreeSet::new();
        let mut profiles = BTreeMap::new();
        for choice in &input.choices {
            let group = batch
                .groups
                .iter()
                .find(|group| group.id == choice.group_id)
                .ok_or_else(invalid_connection)?;
            if !group_keys.insert((&choice.group_id, &choice.key_id))
                || !super::cli_profile_catalog::valid_profile_name(&choice.profile_name)
                || !valid_model_id(&choice.model)
                || !group.key_ids.contains(&choice.key_id)
                || !group.models.contains(&choice.model)
            {
                return Err(invalid_connection());
            }
            if !names.insert(choice.profile_name.to_ascii_lowercase()) {
                return Err(AppError::new(
                    "MODEL_PROFILE_NAME_CONFLICT",
                    format!(
                        "Profile「{}」与本批次其他分组重名，请使用不同名称。",
                        choice.profile_name
                    ),
                    "duplicate profile name in model group batch",
                ));
            }
            let existing = read_profile(
                self.discovery.connections.providers.paths(),
                &choice.profile_name,
            )?;
            if existing.is_some() {
                if !before
                    .preferences
                    .connections
                    .model_groups
                    .contains_key(&choice.profile_name)
                {
                    if let Some(matched) = before
                        .preferences
                        .connections
                        .model_groups
                        .keys()
                        .find(|saved| saved.eq_ignore_ascii_case(&choice.profile_name))
                    {
                        return Err(AppError::new(
                            "MODEL_PROFILE_NAME_CONFLICT",
                            format!(
                                "Profile「{}」与已有受管分组「{matched}」仅大小写不同，请使用原名称「{matched}」并勾选更新，或改用新名称。",
                                choice.profile_name
                            ),
                            "profile name differs only by ASCII case from managed group",
                        ));
                    }
                    return Err(AppError::new(
                        "MODEL_PROFILE_NAME_CONFLICT",
                        format!(
                            "Profile「{}」在配置目录中已有同名文件，且不属于模型分组受管配置，无法直接覆盖，请改名。",
                            choice.profile_name
                        ),
                        "profile file exists outside managed model groups",
                    ));
                }
                if !choice.reuse_existing {
                    return Err(AppError::new(
                        "MODEL_PROFILE_NAME_CONFLICT",
                        format!(
                            "Profile「{}」是已有受管模型分组，请改名或勾选该组的“确认更新已有受管 Profile”。",
                            choice.profile_name
                        ),
                        "managed profile exists without explicit reuse confirmation",
                    ));
                }
                let binding = before
                    .preferences
                    .connections
                    .cli_bindings
                    .get(&choice.profile_name)
                    .ok_or_else(invalid_connection)?;
                if existing.as_deref().map(digest) != binding.profile_sha256 {
                    return Err(AppError::new(
                        "EXTERNAL_MODIFICATION_CONFLICT",
                        format!(
                            "Profile「{}」的配置文件已被外部修改，为避免覆盖外部改动，请改名或先核对原文件。",
                            choice.profile_name
                        ),
                        "managed profile content drifted from recorded sha256",
                    ));
                }
            }
            profiles.insert(choice.profile_name.clone(), existing);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let result = ModelGroupPlan {
            id: id.clone(),
            profile_names: input
                .choices
                .iter()
                .map(|choice| choice.profile_name.clone())
                .collect(),
        };
        let mut plans = self.plans.lock().map_err(|_| invalid_connection())?;
        plans.retain(|_, plan| plan.opened.elapsed() < Duration::from_secs(300));
        if plans.len() >= 8 {
            return Err(invalid_connection());
        }
        plans.insert(
            id,
            PendingPlan {
                opened: Instant::now(),
                batch_id: input.batch_id,
                choices: input.choices,
                before: before.fingerprints,
                profiles,
            },
        );
        Ok(result)
    }

    pub async fn apply(&self, id: &str) -> Result<Vec<SavedModelGroupState>, AppError> {
        let plan = self
            .plans
            .lock()
            .map_err(|_| invalid_connection())?
            .remove(id)
            .ok_or_else(invalid_connection)?;
        if plan.opened.elapsed() > Duration::from_secs(300) {
            return Err(invalid_connection());
        }
        let batch = self.discovery.verified_batch(&plan.batch_id)?;
        let current = ConnectionState::load(self.discovery.connections.providers.paths())?;
        if current.fingerprints != plan.before {
            return Err(invalid_connection());
        }
        for (name, expected) in &plan.profiles {
            if read_profile(self.discovery.connections.providers.paths(), name)? != *expected {
                return Err(invalid_connection());
            }
        }
        let mut next = current.clone();
        let mut names = Vec::new();
        for choice in plan.choices {
            let group = batch
                .groups
                .iter()
                .find(|group| group.id == choice.group_id)
                .ok_or_else(invalid_connection)?;
            let exists_on_disk = plan
                .profiles
                .get(&choice.profile_name)
                .is_some_and(Option::is_some);
            let previous = exists_on_disk
                .then(|| {
                    current
                        .preferences
                        .connections
                        .cli_bindings
                        .get(&choice.profile_name)
                })
                .flatten();
            let auth_mode = choice
                .auth_mode
                .or(previous.and_then(|binding| binding.auth_mode))
                .unwrap_or_default();
            next.preferences.connections.cli_bindings.insert(
                choice.profile_name.clone(),
                ConnectionBinding {
                    connection_id: batch.connection_id.clone(),
                    base_url_id: batch.base_url_id.clone(),
                    api_key_id: choice.key_id,
                    auth_mode: Some(auth_mode),
                    variable: previous
                        .filter(|binding| binding.auth_mode == Some(auth_mode))
                        .and_then(|binding| binding.variable.clone()),
                    profile_sha256: previous.and_then(|binding| binding.profile_sha256.clone()),
                },
            );
            next.preferences.connections.model_groups.insert(
                choice.profile_name.clone(),
                SavedModelGroup {
                    profile_name: choice.profile_name.clone(),
                    connection_id: batch.connection_id.clone(),
                    base_url_id: batch.base_url_id.clone(),
                    key_ids: group.key_ids.clone(),
                    models: group.models.clone(),
                    revision: batch.revision,
                    fetched_at: batch.fetched_at.clone(),
                    initial_model: choice.model,
                },
            );
            names.push(choice.profile_name);
        }
        self.discovery
            .connections
            .commit(&current, next, current.fingerprints.clone(), &names, None)
            .await?;
        self.saved()
    }

    pub fn saved(&self) -> Result<Vec<SavedModelGroupState>, AppError> {
        let state = ConnectionState::load(self.discovery.connections.providers.paths())?;
        Ok(state
            .preferences
            .connections
            .model_groups
            .values()
            .map(|group| {
                let binding = state
                    .preferences
                    .connections
                    .cli_bindings
                    .get(&group.profile_name);
                let current = state
                    .preferences
                    .connections
                    .profiles
                    .get(&group.connection_id);
                let stale = current.is_none_or(|profile| profile.revision != group.revision)
                    || binding.is_none_or(|binding| {
                        binding.connection_id != group.connection_id
                            || binding.base_url_id != group.base_url_id
                            || !group.key_ids.contains(&binding.api_key_id)
                    })
                    || !self.binding_intact(&state, &group.profile_name);
                let key_name = binding
                    .and_then(|binding| {
                        state
                            .secrets
                            .connection_keys
                            .get(&binding.connection_id)?
                            .iter()
                            .find(|key| key.id == binding.api_key_id)
                    })
                    .map(|key| key.name.clone());
                SavedModelGroupState {
                    auth_mode: binding
                        .and_then(|binding| binding.auth_mode)
                        .unwrap_or_default(),
                    group: group.clone(),
                    stale,
                    key_name,
                }
            })
            .collect())
    }

    pub fn command(&self, name: &str, model: &str) -> Result<String, AppError> {
        let state = ConnectionState::load(self.discovery.connections.providers.paths())?;
        let saved = self
            .saved()?
            .into_iter()
            .find(|group| group.group.profile_name == name)
            .filter(|group| !group.stale && group.group.models.iter().any(|item| item == model))
            .ok_or_else(invalid_connection)?;
        if !super::cli_profile_catalog::valid_profile_name(name)
            || !valid_model_id(model)
            || !self.binding_intact(&state, name)
        {
            return Err(invalid_connection());
        }
        let profile = if name.starts_with('-') {
            format!("--profile={name}")
        } else {
            format!("-p {name}")
        };
        let _ = saved;
        Ok(format!("codex {profile} -m {model}"))
    }

    fn binding_intact(&self, state: &ConnectionState, name: &str) -> bool {
        let check = || -> Result<bool, AppError> {
            let binding = state
                .preferences
                .connections
                .cli_bindings
                .get(name)
                .ok_or_else(invalid_connection)?;
            let (_, key) = state.resolve(binding)?;
            super::connection_state::binding_intact(
                self.discovery.connections.providers.paths(),
                &*self.discovery.connections.environment,
                name,
                binding,
                key,
            )
        };
        check().unwrap_or(false)
    }
}
