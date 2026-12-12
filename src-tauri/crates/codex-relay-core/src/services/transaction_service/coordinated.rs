use super::*;
use crate::infrastructure::user_environment::{UserEnvironment, UserValue};
use crate::services::cli_profile_catalog::valid_profile_name;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(crate) struct ProfileFileChange {
    pub name: String,
    pub expected: Option<Vec<u8>>,
    pub replacement: Option<Vec<u8>>,
}

pub(crate) struct EnvironmentChange {
    pub name: String,
    pub expected: [u8; 32],
    pub replacement: UserValue,
}

pub(crate) struct CoordinatedRequest {
    pub files: TransactionRequest,
    pub profiles: Vec<ProfileFileChange>,
    pub environment: Vec<EnvironmentChange>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct ProfileBackup {
    pub version: u32,
    pub files: BTreeMap<String, Option<String>>,
}

pub(crate) fn read_profile(paths: &AppPaths, name: &str) -> Result<Option<Vec<u8>>, AppError> {
    let path = profile_path(paths, name)?;
    match fs::symlink_metadata(&path) {
        Ok(metadata) => {
            if !metadata.is_file() || is_link(&metadata) || metadata.len() > 2 * 1024 * 1024 {
                return Err(unsafe_profile());
            }
            let bytes = fs::read(path)?;
            if bytes.len() > 2 * 1024 * 1024 {
                return Err(unsafe_profile());
            }
            Ok(Some(bytes))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(unsafe_profile()),
    }
}

fn profile_path(paths: &AppPaths, name: &str) -> Result<PathBuf, AppError> {
    if !valid_profile_name(name) {
        return Err(unsafe_profile());
    }
    // 检查每个已存在祖先，拒绝 junction/symlink 导致根目录越界。
    for ancestor in paths.codex_home.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if !metadata.is_dir() || is_link(&metadata) => {
                return Err(unsafe_profile());
            }
            Ok(_) => (),
            Err(error) if error.kind() == ErrorKind::NotFound => (),
            Err(_) => return Err(unsafe_profile()),
        }
    }
    Ok(paths.codex_home.join(format!("{name}.config.toml")))
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_type().is_symlink() || metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn unsafe_profile() -> AppError {
    AppError::new(
        "UNSAFE_PROFILE_PATH",
        "Profile 名称、路径或文件状态不安全，尚未写入。",
        "unsafe managed profile path",
    )
}

impl TransactionService {
    pub(super) fn capture_profile_backup(
        &self,
        snapshot: &FileSnapshot,
        additional_names: impl IntoIterator<Item = String>,
    ) -> Result<Option<Vec<u8>>, AppError> {
        let mut names: BTreeSet<_> = additional_names.into_iter().collect();
        if let Some(bytes) = snapshot.preferences.as_deref() {
            let loaded = crate::services::provider_preference_service::parse_store(bytes)?;
            names.extend(loaded.store.connections.cli_bindings.into_keys());
        }
        if names.is_empty() {
            return Ok(None);
        }
        let files = names
            .into_iter()
            .map(|name| {
                let source = read_profile(&self.paths, &name)?
                    .map(|bytes| String::from_utf8(bytes).map_err(|_| unsafe_profile()))
                    .transpose()?;
                Ok((name, source))
            })
            .collect::<Result<_, AppError>>()?;
        Ok(Some(serde_json::to_vec_pretty(&ProfileBackup {
            version: 1,
            files,
        })?))
    }

    pub(crate) async fn execute_coordinated<F>(
        &self,
        request: CoordinatedRequest,
        environment: Option<&dyn UserEnvironment>,
        validator: F,
    ) -> Result<TransactionOutcome, AppError>
    where
        F: Fn(&AppPaths) -> Result<(), AppError> + Send + Sync,
    {
        self.execute_coordinated_with_preflight(request, environment, || Ok(()), validator)
            .await
    }

    pub(crate) async fn execute_coordinated_with_preflight<P, F>(
        &self,
        request: CoordinatedRequest,
        environment: Option<&dyn UserEnvironment>,
        preflight: P,
        validator: F,
    ) -> Result<TransactionOutcome, AppError>
    where
        P: Fn() -> Result<(), AppError> + Send + Sync,
        F: Fn(&AppPaths) -> Result<(), AppError> + Send + Sync,
    {
        let _guard = self.write_lock.lock().await;
        preflight()?;
        if self.transaction_marker_path().exists() || self.profile_key_recovery_pending() {
            return Err(AppError::new(
                "ROLLBACK_INCOMPLETE",
                "存在待核对的事务，请先检查备份和配置。",
                "pending transaction blocks coordinated write",
            ));
        }
        let initial = self.current_fingerprints()?;
        if request
            .files
            .expected_files
            .as_ref()
            .is_some_and(|expected| expected != &initial)
        {
            return Err(external_modification_conflict());
        }
        let mut names = BTreeSet::new();
        for file in &request.profiles {
            if !names.insert(file.name.to_ascii_lowercase())
                || read_profile(&self.paths, &file.name)? != file.expected
            {
                return Err(external_modification_conflict());
            }
            if let Some(bytes) = &file.replacement {
                validate_managed_file(ManagedFileKind::Config, bytes)?;
            }
        }
        let mut variables = BTreeSet::new();
        let mut originals = Vec::new();
        let mut environment_transaction = if request.environment.is_empty() {
            None
        } else {
            Some(
                environment
                    .ok_or_else(crate::infrastructure::user_environment::unavailable)?
                    .begin()?,
            )
        };
        for change in &request.environment {
            if !crate::services::cli_profile_catalog::valid_variable_name(&change.name)
                || !variables.insert(change.name.to_ascii_uppercase())
                || matches!(change.replacement, UserValue::Unsupported)
            {
                return Err(profile_key_conflict());
            }
            let transaction = environment_transaction
                .as_ref()
                .expect("environment changes have transaction");
            let original = transaction.read(&change.name)?;
            if original == UserValue::Unsupported || original.fingerprint() != change.expected {
                return Err(profile_key_conflict());
            }
            originals.push(original);
        }
        check_variable_ownership(&self.paths, &request, environment)?;
        let snapshot = self.capture_snapshot()?;
        let transaction = ConfigTransaction {
            id: Uuid::new_v4().to_string(),
            operation: request.files.operation,
            provider_id: request.files.provider_id.clone(),
            started_at: Utc::now().to_rfc3339(),
        };
        let profile_bytes = self.capture_profile_backup(
            &snapshot,
            request.profiles.iter().map(|file| file.name.clone()),
        )?;
        let backup = self.backup_service.create_backup_with_profiles(
            &transaction,
            &snapshot,
            profile_bytes.as_deref(),
        )?;
        if self.current_fingerprints()? != initial {
            return Err(external_modification_conflict());
        }
        for file in &request.profiles {
            if read_profile(&self.paths, &file.name)? != file.expected {
                return Err(external_modification_conflict());
            }
        }
        self.write_transaction_marker(&transaction)?;
        let mut committed = false;
        let forward = (|| -> Result<FileSetFingerprint, AppError> {
            check_variable_ownership(&self.paths, &request, environment)?;
            if let Some(tx) = environment_transaction.as_mut() {
                for change in &request.environment {
                    tx.stage(&change.name, &change.replacement)?;
                    if tx.read(&change.name)? != change.replacement {
                        return Err(profile_key_conflict());
                    }
                }
            }
            check_environment(environment, &request.environment, &originals)?;
            preflight()?;
            self.apply_changes(&request.files.changes)?;
            for file in &request.profiles {
                if read_profile(&self.paths, &file.name)? != file.expected {
                    return Err(external_modification_conflict());
                }
                if file.expected != file.replacement {
                    self.write_profile_change(
                        &file.name,
                        file.replacement.as_deref(),
                        WritePhase::Forward,
                    )?;
                }
            }
            self.verify_coordinated_files(&request, &snapshot)?;
            validator(&self.paths)?;
            check_variable_ownership(&self.paths, &request, environment)?;
            check_environment(environment, &request.environment, &originals)?;
            if let Some(tx) = environment_transaction.take() {
                tx.commit()?;
                committed = true;
            }
            let replacements: Vec<_> = request
                .environment
                .iter()
                .map(|change| change.replacement.clone())
                .collect();
            check_environment(environment, &request.environment, &replacements)?;
            check_variable_ownership(&self.paths, &request, environment)?;
            self.verify_coordinated_files(&request, &snapshot)?;
            self.backup_service
                .cleanup_old_backups(MAX_BACKUPS, Some(&transaction.id))?;
            let fingerprints = self.current_fingerprints()?;
            self.file_ops.remove_if_exists(
                &self.transaction_marker_path(),
                ManagedFileKind::TransactionMarker,
                WritePhase::Forward,
            )?;
            Ok(fingerprints)
        })();
        match forward {
            Ok(fingerprints) => Ok(TransactionOutcome {
                transaction,
                backup,
                fingerprints,
            }),
            Err(error) => {
                let mut recovered = environment_transaction
                    .take()
                    .is_none_or(|tx| tx.roll_back().is_ok());
                if check_environment(environment, &request.environment, &originals).is_err() {
                    recovered &= committed
                        && restore_environment(environment, &request.environment, &originals)
                            .is_ok();
                }
                for file in request.profiles.iter().rev() {
                    let current = read_profile(&self.paths, &file.name);
                    if current.as_ref().is_ok_and(|bytes| bytes == &file.expected) {
                        continue;
                    }
                    if !current
                        .as_ref()
                        .is_ok_and(|bytes| bytes == &file.replacement)
                    {
                        recovered = false;
                        continue;
                    }
                    recovered &= self
                        .write_profile_change(
                            &file.name,
                            file.expected.as_deref(),
                            WritePhase::Rollback,
                        )
                        .is_ok();
                    recovered &= read_profile(&self.paths, &file.name)
                        .is_ok_and(|actual| actual == file.expected);
                }
                // 原有四文件回滚前也验证当前内容仍属于本次操作，禁止覆盖第三方写入。
                recovered &= self.restore_fixed_if_unchanged(&request.files.changes, &snapshot);
                if recovered
                    && self
                        .file_ops
                        .remove_if_exists(
                            &self.transaction_marker_path(),
                            ManagedFileKind::TransactionMarker,
                            WritePhase::Rollback,
                        )
                        .is_ok()
                {
                    Err(AppError::new(
                        "TRANSACTION_FAILED_ROLLED_BACK",
                        "保存失败，已验证全部原配置恢复。",
                        format!("coordinated operation failed: {}", error.code()),
                    ))
                } else {
                    Err(AppError::new(
                        "ROLLBACK_INCOMPLETE",
                        "保存未完成，无法确认全部配置已恢复，请核对备份与用户环境变量。",
                        "coordinated rollback incomplete",
                    ))
                }
            }
        }
    }

    fn write_profile_change(
        &self,
        name: &str,
        bytes: Option<&[u8]>,
        phase: WritePhase,
    ) -> Result<(), AppError> {
        let path = profile_path(&self.paths, name)?;
        read_profile(&self.paths, name)?;
        match bytes {
            Some(bytes) => self
                .file_ops
                .write(&path, bytes, ManagedFileKind::Config, phase),
            None => self
                .file_ops
                .remove_if_exists(&path, ManagedFileKind::Config, phase),
        }
    }

    fn verify_coordinated_files(
        &self,
        request: &CoordinatedRequest,
        snapshot: &FileSnapshot,
    ) -> Result<(), AppError> {
        for (path, change, original) in [
            (
                &self.paths.config_file,
                &request.files.changes.config,
                snapshot.config.as_deref(),
            ),
            (
                &self.paths.auth_file,
                &request.files.changes.auth,
                snapshot.auth.as_deref(),
            ),
            (
                &self.paths.providers_file,
                &request.files.changes.providers,
                snapshot.providers.as_deref(),
            ),
            (
                &self.paths.provider_preferences_file,
                &request.files.changes.preferences,
                snapshot.preferences.as_deref(),
            ),
        ] {
            let actual = self.file_ops.read_optional(path)?;
            if matches!(change, FileChange::Unchanged) {
                if actual.as_deref() != original {
                    return Err(external_modification_conflict());
                }
            } else if !change_matches(change, actual.as_deref()) {
                return Err(external_modification_conflict());
            }
        }
        for file in &request.profiles {
            if read_profile(&self.paths, &file.name)? != file.replacement {
                return Err(external_modification_conflict());
            }
        }
        Ok(())
    }

    fn restore_fixed_if_unchanged(&self, changes: &FileChanges, snapshot: &FileSnapshot) -> bool {
        let mut restored = true;
        for (path, kind, change, original) in [
            (
                &self.paths.provider_preferences_file,
                ManagedFileKind::Preferences,
                &changes.preferences,
                snapshot.preferences.as_deref(),
            ),
            (
                &self.paths.providers_file,
                ManagedFileKind::Providers,
                &changes.providers,
                snapshot.providers.as_deref(),
            ),
            (
                &self.paths.auth_file,
                ManagedFileKind::Auth,
                &changes.auth,
                snapshot.auth.as_deref(),
            ),
            (
                &self.paths.config_file,
                ManagedFileKind::Config,
                &changes.config,
                snapshot.config.as_deref(),
            ),
        ] {
            if matches!(change, FileChange::Unchanged) {
                continue;
            }
            let Ok(current) = self.file_ops.read_optional(path) else {
                restored = false;
                continue;
            };
            if current.as_deref() == original {
                continue;
            }
            if !change_matches(change, current.as_deref()) {
                restored = false;
                continue;
            }
            let restore = match original {
                Some(bytes) => self.file_ops.write(path, bytes, kind, WritePhase::Rollback),
                None => self
                    .file_ops
                    .remove_if_exists(path, kind, WritePhase::Rollback),
            };
            restored &= restore.is_ok()
                && self
                    .file_ops
                    .read_optional(path)
                    .is_ok_and(|actual| actual.as_deref() == original);
        }
        restored
    }
}

fn check_variable_ownership(
    paths: &AppPaths,
    request: &CoordinatedRequest,
    environment: Option<&dyn UserEnvironment>,
) -> Result<(), AppError> {
    if request.environment.is_empty() {
        return Ok(());
    }
    let catalog = crate::services::cli_profile_catalog::CliProfileCatalog::read(paths)?;
    let environment =
        environment.ok_or_else(crate::infrastructure::user_environment::unavailable)?;
    for change in &request.environment {
        if environment.system_has_value(&change.name)?
            || catalog
                .default_variable
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(&change.name))
            || catalog.profiles.iter().any(|profile| {
                !request
                    .profiles
                    .iter()
                    .any(|file| file.name.eq_ignore_ascii_case(&profile.name))
                    && profile
                        .variable
                        .as_deref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(&change.name))
            })
        {
            return Err(profile_key_conflict());
        }
    }
    Ok(())
}

fn change_matches(change: &FileChange, actual: Option<&[u8]>) -> bool {
    match change {
        FileChange::Unchanged => true,
        FileChange::Write(bytes) => actual == Some(bytes.as_slice()),
        FileChange::Delete => actual.is_none(),
    }
}

fn check_environment(
    environment: Option<&dyn UserEnvironment>,
    changes: &[EnvironmentChange],
    expected: &[UserValue],
) -> Result<(), AppError> {
    for (change, value) in changes.iter().zip(expected) {
        if environment
            .ok_or_else(crate::infrastructure::user_environment::unavailable)?
            .user_value(&change.name)?
            != *value
        {
            return Err(profile_key_conflict());
        }
    }
    Ok(())
}

fn restore_environment(
    environment: Option<&dyn UserEnvironment>,
    changes: &[EnvironmentChange],
    originals: &[UserValue],
) -> Result<(), AppError> {
    let environment =
        environment.ok_or_else(crate::infrastructure::user_environment::unavailable)?;
    let replacements: Vec<_> = changes
        .iter()
        .map(|change| change.replacement.clone())
        .collect();
    let mut transaction = environment.begin()?;
    for ((change, original), replacement) in changes.iter().zip(originals).zip(&replacements) {
        if transaction.read(&change.name)? != *replacement {
            return Err(profile_key_conflict());
        }
        transaction.stage(&change.name, original)?;
        if transaction.read(&change.name)? != *original {
            return Err(profile_key_conflict());
        }
    }
    check_environment(Some(environment), changes, &replacements)?;
    transaction.commit()?;
    check_environment(Some(environment), changes, originals)
}
