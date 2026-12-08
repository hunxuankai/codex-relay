use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::user_environment::{
    UserEnvironment, UserValue, test_environment::TestEnvironment,
};
use crate::models::connection::*;
use crate::models::provider::ProviderApiKeyDraft;
use crate::services::provider_service::ProviderService;
use std::fs;
use std::sync::Arc;

async fn restore_fixture() -> (
    tempfile::TempDir,
    super::connection_service::ConnectionService,
    Arc<TestEnvironment>,
    ConnectionProfileSummary,
) {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::write(
        paths.codex_home.join("one.config.toml"),
        "# original\napproval_policy = \"on-request\"\n",
    )
    .unwrap();
    let environment = Arc::new(TestEnvironment::default());
    let mut service = ProviderService::new(paths, "test").connection_service();
    service.environment = environment.clone();
    let state = service
        .create(CreateConnectionInput {
            name: "shared".into(),
            base_url_name: "primary".into(),
            base_url: "https://shared.test/v1".into(),
            api_key_name: "main".into(),
            api_key: "test-key-restore-not-real".into(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    (
        root,
        service,
        environment,
        state.profiles.into_iter().next().unwrap(),
    )
}

#[tokio::test]
async fn profile_backup_restores_a_damaged_current_global_toml() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    service
        .bind_cli(BindConnectionInput {
            target: "one".into(),
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let backup = service.providers.list_backups().unwrap().backups[0]
        .directory_name
        .clone();
    fs::write(&service.providers.paths().config_file, "[broken").unwrap();
    assert!(service.restore(&backup).await.unwrap());
    assert!(!service.providers.paths().config_file.exists());
}

#[tokio::test]
async fn ordinary_transaction_backup_includes_owned_profiles_and_can_be_restored() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    service
        .bind_cli(BindConnectionInput {
            target: "one".into(),
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let outcome = service
        .providers
        .transaction_service
        .execute(
            super::transaction_service::TransactionRequest {
                operation: crate::models::transaction::TransactionOperation::UpdateProvider,
                provider_id: None,
                expected_files: Some(service.list().unwrap().fingerprints),
                changes: super::transaction_service::FileChanges::default(),
            },
            |_| Ok(()),
        )
        .await
        .unwrap();
    assert!(
        service
            .restore(&outcome.backup.directory_name)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn restore_before_first_binding_removes_only_owned_variable_and_allows_rebinding() {
    let (_root, service, environment, profile) = restore_fixture().await;
    let input = |fingerprints| BindConnectionInput {
        target: "one".into(),
        connection_id: profile.id.clone(),
        base_url_id: profile.base_urls[0].id.clone(),
        api_key_id: profile.api_keys[0].id.clone(),
        expected_files: fingerprints,
    };
    service
        .bind_cli(input(service.list().unwrap().fingerprints))
        .await
        .unwrap();
    let backups = service.providers.list_backups().unwrap().backups;
    let backup = &backups[0];
    assert!(service.restore(&backup.directory_name).await.unwrap());
    assert!(
        environment
            .user_value(&super::connection_state::profile_variable("one"))
            .unwrap()
            == UserValue::Missing
    );
    assert_eq!(
        fs::read_to_string(service.providers.paths().codex_home.join("one.config.toml")).unwrap(),
        "# original\napproval_policy = \"on-request\"\n"
    );
    service
        .bind_cli(input(service.list().unwrap().fingerprints))
        .await
        .unwrap();
}

#[tokio::test]
async fn missing_required_profile_backup_refuses_restore_before_any_write() {
    let (_root, service, environment, profile) = restore_fixture().await;
    service
        .bind_cli(BindConnectionInput {
            target: "one".into(),
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let backups = service.providers.list_backups().unwrap().backups;
    let backup = &backups[0];
    let paths = service.providers.paths();
    let before = fs::read(&paths.provider_preferences_file).unwrap();
    let before_profile = fs::read(paths.codex_home.join("one.config.toml")).unwrap();
    fs::remove_file(
        paths
            .backups_dir
            .join(&backup.directory_name)
            .join("profiles.json"),
    )
    .unwrap();
    assert!(
        service
            .providers
            .restore_backup(&backup.directory_name)
            .await
            .is_err()
    );
    assert_eq!(fs::read(&paths.provider_preferences_file).unwrap(), before);
    assert_eq!(
        fs::read(paths.codex_home.join("one.config.toml")).unwrap(),
        before_profile
    );
    assert!(
        environment
            .user_value(&super::connection_state::profile_variable("one"))
            .unwrap()
            == UserValue::text("test-key-restore-not-real")
    );
}

#[tokio::test]
async fn connection_backup_does_not_take_ownership_of_unbound_external_profiles() {
    let (_root, service, _environment, _profile) = restore_fixture().await;
    let backups = service.providers.list_backups().unwrap().backups;
    let external = service.providers.paths().codex_home.join("one.config.toml");
    fs::write(&external, "# external change\nmodel = \"external\"\n").unwrap();
    service
        .providers
        .restore_backup(&backups[0].directory_name)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(external).unwrap(),
        "# external change\nmodel = \"external\"\n"
    );
}

#[tokio::test]
async fn unrelated_connection_save_rejects_external_global_url_drift() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::write(&paths.config_file, "[model_providers.a]\nname = \"a\"\nbase_url = \"https://a.test/v1\"\nwire_api = \"responses\"\n").unwrap();
    let service = ProviderService::new(paths.clone(), "test").connection_service();
    let created = service
        .create(CreateConnectionInput {
            name: "shared".into(),
            base_url_name: "primary".into(),
            base_url: "https://shared.test/v1".into(),
            api_key_name: "main".into(),
            api_key: "test-key-drift-not-real".into(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let profile = created
        .profiles
        .iter()
        .find(|profile| profile.name == "shared")
        .unwrap();
    service
        .bind_global(BindConnectionInput {
            target: "a".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: created.fingerprints,
        })
        .await
        .unwrap();
    let external = fs::read_to_string(&paths.config_file)
        .unwrap()
        .replace("https://shared.test/v1", "https://external.test/v1");
    fs::write(&paths.config_file, &external).unwrap();
    let result = service
        .create(CreateConnectionInput {
            name: "unrelated".into(),
            base_url_name: "primary".into(),
            base_url: "https://other.test/v1".into(),
            api_key_name: "main".into(),
            api_key: "test-key-other-not-real".into(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await;
    assert_eq!(result.unwrap_err().code(), "EXTERNAL_MODIFICATION_CONFLICT");
    assert_eq!(fs::read_to_string(&paths.config_file).unwrap(), external);
}

#[tokio::test]
async fn shared_key_save_updates_two_profiles_and_global_auth_without_changing_other_content() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::write(&paths.config_file,"model_provider = \"a\"\n[model_providers.a]\nname = \"a\"\nbase_url = \"https://a.test/v1\"\nwire_api = \"responses\"\n").unwrap();
    for name in ["one", "two"] {
        fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            "# preserved\napproval_policy = \"on-request\"\n",
        )
        .unwrap();
    }
    let environment = Arc::new(TestEnvironment::default());
    let mut service = ProviderService::new(paths.clone(), "test").connection_service();
    service.environment = environment.clone();
    let created = service
        .create(CreateConnectionInput {
            name: "shared".into(),
            base_url_name: "primary".into(),
            base_url: "https://shared.test/v1".into(),
            api_key_name: "main".into(),
            api_key: "test-key-old-not-real".into(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let shared = created
        .profiles
        .iter()
        .find(|item| item.name == "shared")
        .unwrap();
    let (id, url, key) = (
        shared.id.clone(),
        shared.base_urls[0].id.clone(),
        shared.api_keys[0].id.clone(),
    );
    service
        .bind_global(BindConnectionInput {
            target: "a".into(),
            connection_id: id.clone(),
            base_url_id: url.clone(),
            api_key_id: key.clone(),
            expected_files: created.fingerprints,
        })
        .await
        .unwrap();
    for name in ["one", "two"] {
        service
            .bind_cli(BindConnectionInput {
                target: name.into(),
                connection_id: id.clone(),
                base_url_id: url.clone(),
                api_key_id: key.clone(),
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
    }
    let state = service
        .save_keys(SaveConnectionKeysInput {
            connection_id: id,
            entries: vec![ProviderApiKeyDraft {
                id: Some(key),
                name: "renewed".into(),
                api_key: "test-key-new-not-real".into(),
            }],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    assert!(
        fs::read_to_string(&paths.auth_file)
            .unwrap()
            .contains("test-key-new-not-real")
    );
    for name in ["one", "two"] {
        let binding = &state.cli_bindings[name];
        assert!(
            environment
                .user_value(binding.variable.as_deref().unwrap())
                .unwrap()
                == UserValue::text("test-key-new-not-real")
        );
        assert!(
            fs::read_to_string(paths.codex_home.join(format!("{name}.config.toml")))
                .unwrap()
                .contains("# preserved")
        );
    }
    assert!(!serde_json::to_string(&state).unwrap().contains("test-key"));

    // 仅重命名也必须备份全部受管 Profile，恢复不能只恢复私有引用。
    let before_backups = service.providers.list_backups().unwrap().backups;
    let profile = state
        .profiles
        .iter()
        .find(|profile| profile.name == "shared")
        .unwrap();
    let renamed = service
        .save_urls(SaveConnectionUrlsInput {
            connection_id: profile.id.clone(),
            name: "renamed".into(),
            entries: profile
                .base_urls
                .iter()
                .map(|url| crate::models::provider::ProviderBaseUrlDraft {
                    id: Some(url.id.clone()),
                    name: url.name.clone(),
                    url: url.url.clone(),
                })
                .collect(),
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();
    let backup = service
        .providers
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|backup| {
            !before_backups
                .iter()
                .any(|old| old.directory_name == backup.directory_name)
        })
        .unwrap();
    assert!(
        backup
            .files
            .contains(&crate::models::backup::BackupFileName::Profiles)
    );
    let profile = renamed
        .profiles
        .iter()
        .find(|profile| profile.name == "renamed")
        .unwrap();
    service
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![ProviderApiKeyDraft {
                id: Some(profile.api_keys[0].id.clone()),
                name: "third".into(),
                api_key: "test-key-third-not-real".into(),
            }],
            expected_files: renamed.fingerprints,
        })
        .await
        .unwrap();
    assert!(service.restore(&backup.directory_name).await.unwrap());
    let restored = service.list().unwrap();
    assert!(
        restored
            .profiles
            .iter()
            .any(|profile| profile.name == "shared")
    );
    for name in ["one", "two"] {
        assert!(
            environment
                .user_value(restored.cli_bindings[name].variable.as_deref().unwrap())
                .unwrap()
                == UserValue::text("test-key-new-not-real")
        );
    }
}
