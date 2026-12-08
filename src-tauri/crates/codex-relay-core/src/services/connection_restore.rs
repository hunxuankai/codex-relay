use super::connection_service::ConnectionService;
use super::connection_state::{ConnectionState, profile_variable};
use super::connection_store::invalid_connection;
use super::transaction_service::coordinated::{
    CoordinatedRequest, EnvironmentChange, ProfileBackup, ProfileFileChange, read_profile,
};
use super::transaction_service::{FileChange, FileChanges, TransactionRequest};
use crate::error::AppError;
use crate::infrastructure::user_environment::UserValue;
use crate::models::backup::BackupFileName;
use crate::models::transaction::TransactionOperation;
use std::fs;

impl ConnectionService {
    pub(crate) async fn restore(&self, directory: &str) -> Result<bool, AppError> {
        let backups = super::backup_service::BackupService::new(
            self.providers.paths().backups_dir.clone(),
            "restore",
        );
        let metadata = backups.resolve_backup_file(directory, BackupFileName::Metadata)?;
        let sidecar = metadata
            .parent()
            .ok_or_else(invalid_connection)?
            .join("profiles.json");
        if !sidecar.try_exists()? {
            let metadata: serde_json::Value = serde_json::from_slice(&fs::read(&metadata)?)?;
            if metadata
                .get("profilesExisted")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
            {
                return Err(invalid_connection());
            }
            let target_preferences = backups
                .load_snapshot(directory)?
                .preferences
                .as_deref()
                .map(super::provider_preference_service::parse_store)
                .transpose()?
                .map(|loaded| loaded.store);
            if target_preferences
                .as_ref()
                .is_some_and(|store| !store.connections.cli_bindings.is_empty())
            {
                return Err(invalid_connection());
            }
            return Ok(false);
        }
        let safe_path = backups.resolve_backup_file(directory, BackupFileName::Profiles)?;
        if fs::metadata(&safe_path)?.len() > 32 * 1024 * 1024 {
            return Err(invalid_connection());
        }
        let profile_backup: ProfileBackup = serde_json::from_slice(&fs::read(safe_path)?)?;
        if profile_backup.version != 1 {
            return Err(invalid_connection());
        }
        let snapshot = backups.load_snapshot(directory)?;
        let before = ConnectionState::load_for_restore(self.providers.paths())?;
        let mut target = before.clone();
        target.preferences = snapshot
            .preferences
            .as_deref()
            .map(super::provider_preference_service::parse_store)
            .transpose()?
            .map(|loaded| loaded.store)
            .unwrap_or_default();
        target.secrets = snapshot
            .providers
            .as_deref()
            .map(super::provider_secret_service::parse_store)
            .transpose()?
            .map(|loaded| loaded.store)
            .unwrap_or_default();
        for name in target.preferences.connections.cli_bindings.keys() {
            if !profile_backup.files.contains_key(name) {
                return Err(invalid_connection());
            }
        }
        let mut profiles = Vec::new();
        let mut environment = Vec::new();
        for (name, source) in profile_backup.files {
            let current = read_profile(self.providers.paths(), &name)?;
            profiles.push(ProfileFileChange {
                name: name.clone(),
                expected: current,
                replacement: source.map(String::into_bytes),
            });
            let previous = before.preferences.connections.cli_bindings.get(&name);
            let binding = target.preferences.connections.cli_bindings.get(&name);
            if previous.is_some() || binding.is_some() {
                let variable = profile_variable(&name);
                if previous
                    .into_iter()
                    .chain(binding)
                    .any(|item| item.variable.as_deref() != Some(&variable))
                    || self.environment.system_has_value(&variable)?
                {
                    return Err(invalid_connection());
                }
                let original = previous
                    .map(|binding| before.resolve(binding).map(|(_, key)| UserValue::text(key)))
                    .transpose()?
                    .unwrap_or(UserValue::Missing);
                let replacement = binding
                    .map(|binding| target.resolve(binding).map(|(_, key)| UserValue::text(key)))
                    .transpose()?
                    .unwrap_or(UserValue::Missing);
                let value = self.environment.user_value(&variable)?;
                if value != original {
                    return Err(invalid_connection());
                }
                environment.push(EnvironmentChange {
                    name: variable,
                    expected: value.fingerprint(),
                    replacement,
                });
            }
        }
        let change =
            |bytes: Option<Vec<u8>>| bytes.map(FileChange::Write).unwrap_or(FileChange::Delete);
        self.providers
            .transaction_service
            .execute_coordinated(
                CoordinatedRequest {
                    files: TransactionRequest {
                        operation: TransactionOperation::RestoreBackup,
                        provider_id: None,
                        expected_files: Some(before.fingerprints),
                        changes: FileChanges {
                            config: change(snapshot.config),
                            auth: change(snapshot.auth),
                            providers: change(snapshot.providers),
                            preferences: change(snapshot.preferences),
                        },
                    },
                    profiles,
                    environment,
                },
                Some(&*self.environment),
                |_| Ok(()),
            )
            .await?;
        self.environment.notify_changed();
        Ok(true)
    }
}
