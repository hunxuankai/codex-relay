use super::*;
use crate::infrastructure::user_environment::{
    UserEnvironment, UserValue, test_environment::TestEnvironment,
};
use crate::services::transaction_service::coordinated::{
    CoordinatedRequest, EnvironmentChange, ProfileFileChange,
};
use std::sync::atomic::{AtomicBool, Ordering};

struct FailMarkerCleanup(AtomicBool);

struct AddSharedReference;
impl FileOps for AddSharedReference {
    fn read_optional(&self, path: &Path) -> Result<Option<Vec<u8>>, AppError> {
        StdFileOps.read_optional(path)
    }
    fn write(
        &self,
        path: &Path,
        bytes: &[u8],
        kind: ManagedFileKind,
        phase: WritePhase,
    ) -> Result<(), AppError> {
        StdFileOps.write(path, bytes, kind, phase)?;
        if phase == WritePhase::Forward
            && path
                .file_name()
                .is_some_and(|name| name == "one.config.toml")
        {
            fs::write(
                path.with_file_name("external.config.toml"),
                "model_provider = \"shared\"\n[model_providers.shared]\nbase_url = \"https://example.test/v1\"\nenv_key = \"ONE_API_KEY\"\n",
            )?;
        }
        Ok(())
    }
    fn remove_if_exists(
        &self,
        path: &Path,
        kind: ManagedFileKind,
        phase: WritePhase,
    ) -> Result<(), AppError> {
        StdFileOps.remove_if_exists(path, kind, phase)
    }
}

#[tokio::test]
async fn new_external_variable_reference_before_commit_refuses_and_restores_owned_resources() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::write(paths.codex_home.join("one.config.toml"), b"# original\n").unwrap();
    let environment = TestEnvironment::default();
    let old = UserValue::text("test-key-original-not-real");
    environment
        .values
        .lock()
        .unwrap()
        .insert("ONE_API_KEY".into(), old.clone());
    let service = TransactionService::with_file_ops(
        paths.clone(),
        BackupService::new(paths.backups_dir.clone(), "test"),
        Arc::new(AddSharedReference),
    );
    let result = service
        .execute_coordinated(
            CoordinatedRequest {
                files: TransactionRequest {
                    operation: TransactionOperation::UpdateProvider,
                    provider_id: None,
                    expected_files: Some(service.current_fingerprints().unwrap()),
                    changes: FileChanges::default(),
                },
                profiles: vec![ProfileFileChange {
                    name: "one".into(),
                    expected: Some(b"# original\n".to_vec()),
                    replacement: Some(b"model = \"model-a\"\n".to_vec()),
                }],
                environment: vec![EnvironmentChange {
                    name: "ONE_API_KEY".into(),
                    expected: old.fingerprint(),
                    replacement: UserValue::text("test-key-new-not-real"),
                }],
            },
            Some(&environment),
            |_| Ok(()),
        )
        .await;
    assert_eq!(result.unwrap_err().code(), "TRANSACTION_FAILED_ROLLED_BACK");
    assert!(environment.user_value("ONE_API_KEY").unwrap() == old);
    assert_eq!(
        fs::read(paths.codex_home.join("one.config.toml")).unwrap(),
        b"# original\n"
    );
    assert!(paths.codex_home.join("external.config.toml").exists());
}
impl FileOps for FailMarkerCleanup {
    fn read_optional(&self, path: &Path) -> Result<Option<Vec<u8>>, AppError> {
        StdFileOps.read_optional(path)
    }
    fn write(
        &self,
        path: &Path,
        bytes: &[u8],
        kind: ManagedFileKind,
        phase: WritePhase,
    ) -> Result<(), AppError> {
        StdFileOps.write(path, bytes, kind, phase)
    }
    fn remove_if_exists(
        &self,
        path: &Path,
        kind: ManagedFileKind,
        phase: WritePhase,
    ) -> Result<(), AppError> {
        if kind == ManagedFileKind::TransactionMarker
            && phase == WritePhase::Forward
            && !self.0.swap(true, Ordering::SeqCst)
        {
            return Err(AppError::new(
                "TEST_CLEANUP_FAIL",
                "测试清理失败",
                "injected marker cleanup failure",
            ));
        }
        StdFileOps.remove_if_exists(path, kind, phase)
    }
}

#[tokio::test]
async fn post_commit_failure_restores_every_profile_and_environment_variable() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let environment = TestEnvironment::default();
    let old = UserValue::text("test-key-original-not-real");
    let new = UserValue::text("test-key-replacement-not-real");
    let mut env_changes = Vec::new();
    let mut profiles = Vec::new();
    for (name, variable) in [("one", "ONE_API_KEY"), ("two", "TWO_API_KEY")] {
        environment
            .values
            .lock()
            .unwrap()
            .insert(variable.into(), old.clone());
        fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            b"# original\n",
        )
        .unwrap();
        profiles.push(ProfileFileChange {
            name: name.into(),
            expected: Some(b"# original\n".to_vec()),
            replacement: Some(b"model = \"new\"\n".to_vec()),
        });
        env_changes.push(EnvironmentChange {
            name: variable.into(),
            expected: old.fingerprint(),
            replacement: new.clone(),
        });
    }
    let transactions = TransactionService::with_file_ops(
        paths.clone(),
        BackupService::new(paths.backups_dir.clone(), "test"),
        Arc::new(FailMarkerCleanup(AtomicBool::new(false))),
    );
    let result = transactions
        .execute_coordinated(
            CoordinatedRequest {
                files: TransactionRequest {
                    operation: TransactionOperation::UpdateProvider,
                    provider_id: None,
                    expected_files: Some(transactions.current_fingerprints().unwrap()),
                    changes: FileChanges::default(),
                },
                profiles,
                environment: env_changes,
            },
            Some(&environment),
            |_| Ok(()),
        )
        .await;
    assert_eq!(result.unwrap_err().code(), "TRANSACTION_FAILED_ROLLED_BACK");
    for (name, variable) in [("one", "ONE_API_KEY"), ("two", "TWO_API_KEY")] {
        assert!(environment.user_value(variable).unwrap() == old);
        assert_eq!(
            fs::read(paths.codex_home.join(format!("{name}.config.toml"))).unwrap(),
            b"# original\n"
        );
    }
    assert!(!transactions.transaction_marker_path().exists());
}

#[tokio::test]
async fn profile_file_transaction_restores_absence_after_verification_failure() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let service = TransactionService::new(
        paths.clone(),
        BackupService::new(paths.backups_dir.clone(), "test"),
    );
    let request = CoordinatedRequest {
        files: TransactionRequest {
            operation: TransactionOperation::UpdateProvider,
            provider_id: None,
            expected_files: Some(service.current_fingerprints().unwrap()),
            changes: FileChanges::default(),
        },
        profiles: vec![ProfileFileChange {
            name: "group-one".into(),
            expected: None,
            replacement: Some(b"model = \"model-a\"\n".to_vec()),
        }],
        environment: vec![],
    };
    let result = service
        .execute_coordinated(request, None, |_| {
            Err(AppError::new("TEST_FAIL", "测试失败", "intentional"))
        })
        .await;
    assert_eq!(result.unwrap_err().code(), "TRANSACTION_FAILED_ROLLED_BACK");
    assert!(!paths.codex_home.join("group-one.config.toml").exists());
    assert!(!service.transaction_marker_path().exists());
}
