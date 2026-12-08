use super::connection_service::ConnectionService;
use super::connection_state::{ConnectionState, digest};
use super::connection_store::invalid_connection;
use crate::error::AppError;
use crate::models::model_discovery::*;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

#[derive(Clone)]
pub struct ModelDiscoveryService {
    pub(crate) connections: ConnectionService,
    batches: Arc<Mutex<BTreeMap<String, StoredBatch>>>,
}

struct StoredBatch {
    result: ModelDiscoveryBatch,
    source: String,
    cancel: watch::Sender<bool>,
}

impl ModelDiscoveryService {
    pub fn new(connections: ConnectionService) -> Self {
        Self {
            connections,
            batches: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    pub fn start(&self, input: StartModelDiscoveryInput) -> Result<ModelDiscoveryBatch, AppError> {
        let state = ConnectionState::load(self.connections.providers.paths())?;
        let profile = state
            .preferences
            .connections
            .profiles
            .get(&input.connection_id)
            .ok_or_else(invalid_connection)?;
        let url = profile
            .base_urls
            .iter()
            .find(|url| url.id == input.base_url_id)
            .ok_or_else(invalid_connection)?
            .url
            .clone();
        let keys = state
            .secrets
            .connection_keys
            .get(&input.connection_id)
            .cloned()
            .filter(|keys| !keys.is_empty())
            .ok_or_else(invalid_connection)?;
        let proxy = if input.use_proxy {
            let settings = super::settings_service::SettingsService::new(
                self.connections.providers.paths().clone(),
            )
            .load_read_only()?;
            if !settings.network_proxy.enabled || settings.network_proxy.url.is_empty() {
                return Err(AppError::new(
                    "MODEL_PROXY_DISABLED",
                    "请先启用 Relay 网络代理。",
                    "model proxy unavailable",
                ));
            }
            Some(settings.network_proxy.url)
        } else {
            None
        };
        let previous = input
            .retry_batch_id
            .as_deref()
            .map(|id| self.get(id))
            .transpose()?;
        if previous.as_ref().is_some_and(|batch| {
            batch.running
                || batch.stale
                || batch.connection_id != input.connection_id
                || batch.base_url_id != input.base_url_id
        }) {
            return Err(invalid_connection());
        }
        let results = keys
            .iter()
            .map(|key| {
                previous
                    .as_ref()
                    .and_then(|batch| {
                        batch.results.iter().find(|result| {
                            result.key_id == key.id && result.status == ModelResultStatus::Success
                        })
                    })
                    .cloned()
                    .unwrap_or(ModelKeyResult {
                        key_id: key.id.clone(),
                        key_name: key.name.clone(),
                        status: ModelResultStatus::Pending,
                        models: Vec::new(),
                        message: None,
                    })
            })
            .collect();
        let id = uuid::Uuid::new_v4().to_string();
        let result = ModelDiscoveryBatch {
            id: id.clone(),
            connection_id: input.connection_id,
            base_url_id: input.base_url_id,
            revision: profile.revision,
            fetched_at: chrono::Utc::now().to_rfc3339(),
            running: true,
            stale: false,
            results,
            groups: Vec::new(),
        };
        let source = target_fingerprint(&state, &result)?;
        let (sender, mut cancel) = watch::channel(false);
        {
            let mut batches = self.batches.lock().map_err(|_| invalid_connection())?;
            if batches.values().any(|batch| batch.result.running) {
                return Err(AppError::new(
                    "MODEL_DISCOVERY_BUSY",
                    "已有模型获取任务正在运行。",
                    "model batch active",
                ));
            }
            while batches.len() >= 8 {
                if let Some(oldest) = batches.keys().next().cloned() {
                    batches.remove(&oldest);
                }
            }
            batches.insert(
                id.clone(),
                StoredBatch {
                    result: result.clone(),
                    source,
                    cancel: sender,
                },
            );
        }
        let service = self.clone();
        tokio::spawn(async move {
            let all_keys: Vec<_> = keys.iter().map(|key| key.api_key.clone()).collect();
            for key in keys {
                let should_run = service
                    .update(&id, |batch| {
                        let Some(row) = batch.results.iter_mut().find(|row| row.key_id == key.id)
                        else {
                            return false;
                        };
                        if row.status == ModelResultStatus::Success {
                            return false;
                        }
                        if *cancel.borrow() {
                            row.status = ModelResultStatus::Cancelled;
                            return false;
                        }
                        row.status = ModelResultStatus::Running;
                        true
                    })
                    .unwrap_or(false);
                if !should_run {
                    continue;
                }
                let fetched = crate::infrastructure::model_http::fetch_models(
                    &url,
                    &key.api_key,
                    proxy.as_deref(),
                    &mut cancel,
                )
                .await;
                let fetched = fetched.and_then(|models| {
                    if models
                        .iter()
                        .any(|model| all_keys.iter().any(|key| model.contains(key)))
                    {
                        Err("模型列表包含敏感内容")
                    } else {
                        Ok(models)
                    }
                });
                service.update(&id, |batch| {
                    if let Some(row) = batch.results.iter_mut().find(|row| row.key_id == key.id) {
                        match fetched {
                            Ok(models) if !*cancel.borrow() => {
                                row.status = ModelResultStatus::Success;
                                row.models = models;
                            }
                            _ if *cancel.borrow() => {
                                row.status = ModelResultStatus::Cancelled;
                                row.models.clear();
                            }
                            Err(message) => {
                                row.status = ModelResultStatus::Failed;
                                row.message = Some(message.into());
                            }
                            Ok(_) => {
                                row.status = ModelResultStatus::Cancelled;
                            }
                        }
                    }
                });
            }
            service.update(&id, |batch| {
                batch.running = false;
                batch.groups = group_model_results(&batch.results);
            });
        });
        Ok(result)
    }

    pub fn get(&self, id: &str) -> Result<ModelDiscoveryBatch, AppError> {
        let state = ConnectionState::load(self.connections.providers.paths())?;
        let batches = self.batches.lock().map_err(|_| invalid_connection())?;
        let batch = batches.get(id).ok_or_else(invalid_connection)?;
        let mut result = batch.result.clone();
        result.stale =
            target_fingerprint(&state, &result).map_or(true, |source| source != batch.source);
        if result.stale {
            let _ = batch.cancel.send(true);
            result.groups.clear();
        }
        Ok(result)
    }

    pub fn cancel(&self, id: &str) -> Result<(), AppError> {
        let batches = self.batches.lock().map_err(|_| invalid_connection())?;
        let batch = batches.get(id).ok_or_else(invalid_connection)?;
        if batch.result.running {
            batch.cancel.send(true).map_err(|_| invalid_connection())?;
        }
        Ok(())
    }

    fn update<T>(&self, id: &str, update: impl FnOnce(&mut ModelDiscoveryBatch) -> T) -> Option<T> {
        let mut batches = self.batches.lock().ok()?;
        Some(update(&mut batches.get_mut(id)?.result))
    }

    pub(crate) fn verified_batch(&self, id: &str) -> Result<ModelDiscoveryBatch, AppError> {
        let batch = self.get(id)?;
        if batch.running || batch.stale {
            return Err(invalid_connection());
        }
        Ok(batch)
    }
}

fn target_fingerprint(
    state: &ConnectionState,
    batch: &ModelDiscoveryBatch,
) -> Result<String, AppError> {
    let profile = state
        .preferences
        .connections
        .profiles
        .get(&batch.connection_id)
        .ok_or_else(invalid_connection)?;
    let url = profile
        .base_urls
        .iter()
        .find(|entry| entry.id == batch.base_url_id)
        .ok_or_else(invalid_connection)?;
    let keys = state
        .secrets
        .connection_keys
        .get(&batch.connection_id)
        .ok_or_else(invalid_connection)?;
    let document = serde_json::json!({"url":url.url,"keys":keys.iter().map(|key|(&key.id,&key.api_key)).collect::<Vec<_>>(),"revision":profile.revision});
    Ok(digest(&serde_json::to_vec(&document)?))
}

pub fn group_model_results(results: &[ModelKeyResult]) -> Vec<ModelGroup> {
    let mut groups: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for result in results
        .iter()
        .filter(|result| result.status == ModelResultStatus::Success && !result.models.is_empty())
    {
        let mut models = result.models.clone();
        models.sort();
        models.dedup();
        groups
            .entry(models)
            .or_default()
            .push(result.key_id.clone());
    }
    groups
        .into_iter()
        .map(|(models, key_ids)| ModelGroup {
            id: super::connection_state::digest(
                serde_json::to_string(&models)
                    .expect("model IDs serialize")
                    .as_bytes(),
            ),
            models,
            key_ids,
        })
        .collect()
}
