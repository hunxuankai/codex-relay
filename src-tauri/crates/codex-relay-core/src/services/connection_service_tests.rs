use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::user_environment::{
    UserEnvironment, UserValue, test_environment::TestEnvironment,
};
use crate::models::cli_profile::ProfileAuthMode;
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
async fn mixed_auth_bindings_sync_keys_and_preserve_each_profile_mode() {
    use crate::models::cli_profile::ProfileAuthMode;
    let (_root, service, environment, profile) = restore_fixture().await;
    fs::write(
        service.providers.paths().codex_home.join("two.config.toml"),
        "# second\n",
    )
    .unwrap();
    for (name, mode) in [
        ("one", ProfileAuthMode::BearerToken),
        ("two", ProfileAuthMode::EnvKey),
    ] {
        service
            .bind_cli(BindConnectionInput {
                auth_mode: Some(mode),
                target: name.into(),
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
    }
    let state = service
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![ProviderApiKeyDraft {
                id: Some(profile.api_keys[0].id.clone()),
                name: "renewed".into(),
                api_key: "test-key-mixed-new-not-real".into(),
            }],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(
        state.cli_bindings["one"].auth_mode,
        Some(ProfileAuthMode::BearerToken)
    );
    assert!(state.cli_bindings["one"].variable.is_none());
    let content =
        fs::read_to_string(service.providers.paths().codex_home.join("one.config.toml")).unwrap();
    let document: toml_edit::DocumentMut = content.parse().unwrap();
    let route = document["model_provider"].as_str().unwrap();
    assert!(
        document["model_providers"][route]["experimental_bearer_token"].as_str()
            == Some("test-key-mixed-new-not-real")
    );
    assert!(document["model_providers"][route].get("env_key").is_none());
    assert!(
        environment
            .user_value(&super::connection_state::profile_variable("one"))
            .unwrap()
            == UserValue::Missing
    );
    assert!(
        environment
            .user_value(state.cli_bindings["two"].variable.as_deref().unwrap())
            .unwrap()
            == UserValue::text("test-key-mixed-new-not-real")
    );
    let listed = service.providers.cli_profile_service().list().unwrap();
    let token_status = listed
        .profiles
        .iter()
        .find(|profile| profile.name == "one")
        .unwrap()
        .key_status
        .as_ref()
        .unwrap();
    assert_eq!(token_status.matched_key_name.as_deref(), Some("renewed"));
}

#[tokio::test]
async fn restores_bearer_and_env_snapshots_without_claiming_retired_variables() {
    use crate::models::cli_profile::ProfileAuthMode;
    let (_root, service, environment, profile) = restore_fixture().await;
    let bind = |mode, fingerprints| BindConnectionInput {
        auth_mode: Some(mode),
        target: "one".into(),
        connection_id: profile.id.clone(),
        base_url_id: profile.base_urls[0].id.clone(),
        api_key_id: profile.api_keys[0].id.clone(),
        expected_files: fingerprints,
    };
    service
        .bind_cli(bind(
            ProfileAuthMode::EnvKey,
            service.list().unwrap().fingerprints,
        ))
        .await
        .unwrap();
    let env_source =
        fs::read(service.providers.paths().codex_home.join("one.config.toml")).unwrap();
    service
        .bind_cli(bind(
            ProfileAuthMode::BearerToken,
            service.list().unwrap().fingerprints,
        ))
        .await
        .unwrap();
    let env_backup = service.providers.list_backups().unwrap().backups[0]
        .directory_name
        .clone();
    let token_source =
        fs::read(service.providers.paths().codex_home.join("one.config.toml")).unwrap();
    let outcome = service
        .providers
        .transaction_service
        .execute(
            super::transaction_service::TransactionRequest {
                operation: crate::models::transaction::TransactionOperation::UpdateProvider,
                provider_id: None,
                expected_files: Some(service.list().unwrap().fingerprints),
                changes: Default::default(),
            },
            |_| Ok(()),
        )
        .await
        .unwrap();
    let variable = super::connection_state::profile_variable("one");
    environment.values.lock().unwrap().insert(
        variable.clone(),
        UserValue::text("test-key-retired-external-not-real"),
    );
    assert!(
        service
            .restore(&outcome.backup.directory_name)
            .await
            .unwrap()
    );
    assert_eq!(
        fs::read(service.providers.paths().codex_home.join("one.config.toml")).unwrap(),
        token_source
    );
    assert!(
        environment.user_value(&variable).unwrap()
            == UserValue::text("test-key-retired-external-not-real")
    );
    assert!(service.restore(&env_backup).await.is_err());
    environment.values.lock().unwrap().remove(&variable);
    assert!(service.restore(&env_backup).await.unwrap());
    assert_eq!(
        fs::read(service.providers.paths().codex_home.join("one.config.toml")).unwrap(),
        env_source
    );
    assert!(
        environment.user_value(&variable).unwrap() == UserValue::text("test-key-restore-not-real")
    );
}

#[tokio::test]
async fn switching_back_to_env_keeps_retired_values_and_selects_a_fresh_variable() {
    use crate::models::cli_profile::ProfileAuthMode;
    let (_root, service, environment, profile) = restore_fixture().await;
    let bind = |mode, fingerprints| BindConnectionInput {
        auth_mode: Some(mode),
        target: "one".into(),
        connection_id: profile.id.clone(),
        base_url_id: profile.base_urls[0].id.clone(),
        api_key_id: profile.api_keys[0].id.clone(),
        expected_files: fingerprints,
    };
    service
        .bind_cli(bind(
            ProfileAuthMode::EnvKey,
            service.list().unwrap().fingerprints,
        ))
        .await
        .unwrap();
    let old_variable = service.list().unwrap().cli_bindings["one"]
        .variable
        .clone()
        .unwrap();
    service
        .bind_cli(bind(
            ProfileAuthMode::BearerToken,
            service.list().unwrap().fingerprints,
        ))
        .await
        .unwrap();
    environment.values.lock().unwrap().insert(
        old_variable.clone(),
        UserValue::text("test-key-external-retired-not-real"),
    );
    let result = service
        .bind_cli(bind(
            ProfileAuthMode::EnvKey,
            service.list().unwrap().fingerprints,
        ))
        .await
        .unwrap();
    let variable = result.cli_bindings["one"].variable.as_deref().unwrap();
    assert_ne!(variable, old_variable);
    assert!(
        environment.user_value(&old_variable).unwrap()
            == UserValue::text("test-key-external-retired-not-real")
    );
    assert!(
        environment.user_value(variable).unwrap() == UserValue::text("test-key-restore-not-real")
    );
}

#[tokio::test]
async fn token_binding_avoids_existing_provider_routes_and_inherited_env_fields() {
    use crate::models::cli_profile::ProfileAuthMode;
    let (_root, service, _environment, profile) = restore_fixture().await;
    let route = format!("relay-{}", &super::connection_state::digest(b"one")[..20]);
    let base = format!(
        "[model_providers.{route}]\nname = 'External'\nbase_url = 'https://external.test'\nenv_key = 'EXTERNAL_API_KEY'\n"
    );
    fs::write(&service.providers.paths().config_file, &base).unwrap();
    let original = format!(
        "# original\nmodel = 'preserved-model'\n[model_providers.{route}]\nname = 'External local'\nbase_url = 'https://external.test'\ncustom = 42\n"
    );
    fs::write(
        service.providers.paths().codex_home.join("one.config.toml"),
        &original,
    )
    .unwrap();
    service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::BearerToken),
            target: "one".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let actual: toml_edit::DocumentMut =
        fs::read_to_string(service.providers.paths().codex_home.join("one.config.toml"))
            .unwrap()
            .parse()
            .unwrap();
    assert_ne!(actual["model_provider"].as_str(), Some(route.as_str()));
    assert_eq!(
        actual["model_providers"][&route]["custom"].as_integer(),
        Some(42)
    );
    assert_eq!(actual["model"].as_str(), Some("preserved-model"));
    assert_eq!(
        fs::read_to_string(&service.providers.paths().config_file).unwrap(),
        base
    );
}

#[tokio::test]
async fn profile_backup_restores_a_damaged_current_global_toml() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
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
            auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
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
        auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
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
            auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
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
async fn unrelated_connection_create_preserves_external_global_url_drift() {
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
            auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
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
    let result = result.unwrap();
    assert!(
        result
            .profiles
            .iter()
            .any(|profile| profile.name == "unrelated")
    );
    assert_eq!(result.global_bindings["a"].connection_id, profile.id);
    assert_eq!(fs::read_to_string(&paths.config_file).unwrap(), external);
    assert!(!paths.auth_file.exists());

    // 显式保存同一个全局关联也须检查目标，不能把旧路由漂移当作无关操作。
    let backups = service.providers.list_backups().unwrap().backups.len();
    let error = service
        .bind_global(BindConnectionInput {
            auth_mode: None,
            target: "a".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: result.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(error.code(), "EXTERNAL_MODIFICATION_CONFLICT");
    assert_eq!(service.list().unwrap().fingerprints, result.fingerprints);
    assert_eq!(
        service.providers.list_backups().unwrap().backups.len(),
        backups
    );
}

#[tokio::test]
async fn unrelated_connection_create_preserves_drifted_cli_files_and_credentials() {
    use crate::models::cli_profile::ProfileAuthMode;
    for (mode, drift) in [
        (ProfileAuthMode::BearerToken, "file"),
        (ProfileAuthMode::BearerToken, "missing"),
        (ProfileAuthMode::EnvKey, "file"),
        (ProfileAuthMode::EnvKey, "missing"),
        (ProfileAuthMode::EnvKey, "environment"),
    ] {
        let (_root, service, environment, profile) = restore_fixture().await;
        let bound = service
            .bind_cli(BindConnectionInput {
                auth_mode: Some(mode),
                target: "one".into(),
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
        let path = service.providers.paths().codex_home.join("one.config.toml");
        match drift {
            "file" => fs::write(&path, "# external\nmodel = 'external'\n").unwrap(),
            "missing" => fs::remove_file(&path).unwrap(),
            "environment" => {
                let variable = bound.cli_bindings["one"].variable.as_ref().unwrap();
                environment.values.lock().unwrap().insert(
                    variable.clone(),
                    UserValue::text("test-key-external-not-real"),
                );
            }
            _ => unreachable!(),
        }
        let external_file = fs::read(&path).ok();
        let external_values = environment.values.lock().unwrap().clone();
        let before = service.list().unwrap();
        let result = service
            .create(CreateConnectionInput {
                name: "independent".into(),
                base_url_name: "primary".into(),
                base_url: "https://independent.test/v1".into(),
                api_key_name: "primary".into(),
                api_key: "test-key-independent-not-real".into(),
                expected_files: before.fingerprints.clone(),
            })
            .await
            .unwrap();
        assert!(
            result
                .profiles
                .iter()
                .any(|profile| profile.name == "independent")
        );
        assert_eq!(result.cli_bindings, before.cli_bindings);
        assert_eq!(result.fingerprints.config, before.fingerprints.config);
        assert_eq!(result.fingerprints.auth, before.fingerprints.auth);
        assert!(fs::read(&path).ok() == external_file);
        assert!(*environment.values.lock().unwrap() == external_values);

        // 同一漂移目标若确实需要同步，仍须拒绝且不能留下部分写入。
        let backups = service.providers.list_backups().unwrap().backups.len();
        let error = service
            .save_keys(SaveConnectionKeysInput {
                connection_id: profile.id.clone(),
                entries: vec![ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "changed".into(),
                    api_key: "test-key-changed-not-real".into(),
                }],
                expected_files: result.fingerprints.clone(),
            })
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EXTERNAL_MODIFICATION_CONFLICT");
        assert_eq!(service.list().unwrap().fingerprints, result.fingerprints);
        assert_eq!(
            service.providers.list_backups().unwrap().backups.len(),
            backups
        );
        assert!(fs::read(&path).ok() == external_file);
        assert!(*environment.values.lock().unwrap() == external_values);

        // 新档案显式关联另一个 Profile 时，只验证这次真正写入的目标。
        let independent = result
            .profiles
            .iter()
            .find(|profile| profile.name == "independent")
            .unwrap();
        fs::write(
            service.providers.paths().codex_home.join("two.config.toml"),
            "# new cli\n",
        )
        .unwrap();
        let linked = service
            .bind_cli(BindConnectionInput {
                auth_mode: Some(ProfileAuthMode::BearerToken),
                target: "two".into(),
                connection_id: independent.id.clone(),
                base_url_id: independent.base_urls[0].id.clone(),
                api_key_id: independent.api_keys[0].id.clone(),
                expected_files: result.fingerprints,
            })
            .await
            .unwrap();
        assert_eq!(linked.cli_bindings["two"].connection_id, independent.id);
        assert_eq!(linked.cli_bindings["one"], before.cli_bindings["one"]);
        assert!(fs::read(&path).ok() == external_file);
        assert!(*environment.values.lock().unwrap() == external_values);
    }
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
            auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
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
                auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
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

#[tokio::test]
async fn legacy_model_group_snapshot_is_preserved_but_not_applied_to_new_profile() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    let mut state = super::connection_state::ConnectionState::load(&paths).unwrap();
    let snapshot = SavedModelGroup {
        profile_name: "new-slot".into(),
        connection_id: profile.id.clone(),
        base_url_id: profile.base_urls[0].id.clone(),
        key_ids: vec![profile.api_keys[0].id.clone()],
        models: vec!["gpt-6-astra".into()],
        revision: state.preferences.connections.profiles[&profile.id].revision,
        fetched_at: "2026-12-10T00:00:00Z".into(),
        initial_model: "gpt-6-astra".into(),
    };
    state
        .preferences
        .connections
        .model_groups
        .insert(snapshot.profile_name.clone(), snapshot.clone());
    fs::write(
        &paths.provider_preferences_file,
        super::provider_preference_service::serialize_store(&state.preferences).unwrap(),
    )
    .unwrap();

    service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            entries: vec![CreateCliProfileEntry {
                profile_name: "new-slot".into(),
                api_key_id: profile.api_keys[0].id.clone(),
                auth_mode: Some(ProfileAuthMode::BearerToken),
                model: None,
                overwrite_existing: false,
            }],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();

    let config = fs::read_to_string(paths.codex_home.join("new-slot.config.toml")).unwrap();
    assert!(
        !config
            .lines()
            .any(|line| line.trim_start().starts_with("model ="))
    );
    let saved = super::connection_state::ConnectionState::load(&paths).unwrap();
    assert_eq!(
        saved.preferences.connections.model_groups.get("new-slot"),
        Some(&snapshot)
    );

    let deleted = service
        .delete_cli_profile("new-slot", saved.fingerprints)
        .await
        .unwrap();
    let after_delete = super::connection_state::ConnectionState::load(&paths).unwrap();
    assert!(
        !after_delete
            .preferences
            .connections
            .model_groups
            .contains_key("new-slot")
    );
    assert!(!paths.codex_home.join("new-slot.config.toml").exists());
    assert!(!deleted.cli_bindings.contains_key("new-slot"));

    let orphan_snapshot = SavedModelGroup {
        profile_name: "orphan-slot".into(),
        ..snapshot
    };
    let mut before_connection_delete =
        super::connection_state::ConnectionState::load(&paths).unwrap();
    before_connection_delete
        .preferences
        .connections
        .model_groups
        .insert(orphan_snapshot.profile_name.clone(), orphan_snapshot);
    fs::write(
        &paths.provider_preferences_file,
        super::provider_preference_service::serialize_store(&before_connection_delete.preferences)
            .unwrap(),
    )
    .unwrap();

    service
        .delete(&profile.id, service.list().unwrap().fingerprints)
        .await
        .unwrap();
    let after_connection_delete = super::connection_state::ConnectionState::load(&paths).unwrap();
    assert!(
        !after_connection_delete
            .preferences
            .connections
            .profiles
            .contains_key(&profile.id)
    );
    assert!(
        !after_connection_delete
            .preferences
            .connections
            .model_groups
            .contains_key("orphan-slot")
    );
}

#[tokio::test]
async fn create_cli_profiles_supports_multi_key_parallel_and_overwrite_confirmation() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let environment = Arc::new(TestEnvironment::default());
    let mut service = ProviderService::new(paths.clone(), "test").connection_service();
    service.environment = environment.clone();
    let initial = service.list().unwrap();
    let created = service
        .create(CreateConnectionInput {
            name: "ChatFlows".into(),
            base_url_name: "主地址".into(),
            base_url: "https://chatflows.example.test/v1".into(),
            api_key_name: "主密钥".into(),
            api_key: "test-key-cf-one-not-real".into(),
            expected_files: initial.fingerprints,
        })
        .await
        .unwrap();
    let profile = created
        .profiles
        .iter()
        .find(|item| item.name == "ChatFlows")
        .unwrap();
    let conn_id = profile.id.clone();
    let url_id = profile.base_urls[0].id.clone();
    let key_one_id = profile.api_keys[0].id.clone();
    let with_two_keys = service
        .save_keys(SaveConnectionKeysInput {
            connection_id: conn_id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(key_one_id.clone()),
                    name: "主密钥".into(),
                    api_key: "test-key-cf-one-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: None,
                    name: "备用密钥".into(),
                    api_key: "test-key-cf-two-not-real".into(),
                },
            ],
            expected_files: created.fingerprints,
        })
        .await
        .unwrap();
    let updated_profile = with_two_keys
        .profiles
        .iter()
        .find(|item| item.id == conn_id)
        .unwrap();
    let key_two_id = updated_profile
        .api_keys
        .iter()
        .find(|item| item.name == "备用密钥")
        .unwrap()
        .id
        .clone();

    // 批量为同一个供应商的两把 Key 创建两个独立 Profile（一把配置内 Token + 指定模型，一把环境变量 + 不固定模型）
    let after_create = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: conn_id.clone(),
            base_url_id: url_id.clone(),
            entries: vec![
                CreateCliProfileEntry {
                    profile_name: "cf-k1".into(),
                    api_key_id: key_one_id.clone(),
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    model: Some("gpt-6-astra".into()),
                    overwrite_existing: false,
                },
                CreateCliProfileEntry {
                    profile_name: "cf-k2".into(),
                    api_key_id: key_two_id.clone(),
                    auth_mode: Some(ProfileAuthMode::EnvKey),
                    model: None,
                    overwrite_existing: false,
                },
            ],
            expected_files: with_two_keys.fingerprints,
        })
        .await
        .unwrap();

    assert!(
        !serde_json::to_string(&after_create)
            .unwrap()
            .contains("test-key-cf")
    );
    let k1_text = fs::read_to_string(paths.codex_home.join("cf-k1.config.toml")).unwrap();
    let k2_text = fs::read_to_string(paths.codex_home.join("cf-k2.config.toml")).unwrap();
    assert!(k1_text.contains("test-key-cf-one-not-real"));
    assert!(k1_text.contains("model = \"gpt-6-astra\""));
    assert!(!k2_text.contains("test-key-cf-two-not-real"));
    assert!(!k2_text.contains("model = "));
    let k2_var = after_create.cli_bindings["cf-k2"]
        .variable
        .as_deref()
        .unwrap();
    assert!(environment.user_value(k2_var).unwrap() == UserValue::text("test-key-cf-two-not-real"));

    // 同名未勾选覆盖被拒绝；大小写差异也被拒绝
    let no_overwrite = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: conn_id.clone(),
            base_url_id: url_id.clone(),
            entries: vec![CreateCliProfileEntry {
                profile_name: "cf-k1".into(),
                api_key_id: key_two_id.clone(),
                auth_mode: Some(ProfileAuthMode::BearerToken),
                model: None,
                overwrite_existing: false,
            }],
            expected_files: after_create.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(no_overwrite.code(), "CLI_PROFILE_NAME_CONFLICT");

    let case_mismatch = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: conn_id.clone(),
            base_url_id: url_id.clone(),
            entries: vec![CreateCliProfileEntry {
                profile_name: "CF-K1".into(),
                api_key_id: key_two_id.clone(),
                auth_mode: Some(ProfileAuthMode::BearerToken),
                model: None,
                overwrite_existing: true,
            }],
            expected_files: after_create.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(case_mismatch.code(), "CLI_PROFILE_NAME_CONFLICT");

    // 勾选确认覆盖已有受管 Profile：成功切换 Key 且保留已有未知字段
    let overwritten_managed = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: conn_id.clone(),
            base_url_id: url_id.clone(),
            entries: vec![CreateCliProfileEntry {
                profile_name: "cf-k1".into(),
                api_key_id: key_two_id.clone(),
                auth_mode: Some(ProfileAuthMode::BearerToken),
                model: Some("gpt-6.1-sol".into()),
                overwrite_existing: true,
            }],
            expected_files: after_create.fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(
        overwritten_managed.cli_bindings["cf-k1"].api_key_id,
        key_two_id
    );
    let k1_updated = fs::read_to_string(paths.codex_home.join("cf-k1.config.toml")).unwrap();
    assert!(k1_updated.contains("test-key-cf-two-not-real"));
    assert!(k1_updated.contains("model = \"gpt-6.1-sol\""));

    // 未受管的外部 Profile：未勾选拦截，勾选覆盖后保留未知注释并可通过备份恢复
    let manual_path = paths.codex_home.join("manual-slot.config.toml");
    let original_manual = "# keep-this-comment\ncustom_note = \"yes\"\nmodel_provider = \"old\"\n[model_providers.old]\nbase_url = \"https://old.example.test/v1\"\n";
    fs::write(&manual_path, original_manual).unwrap();
    let unmanaged_blocked = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: conn_id.clone(),
            base_url_id: url_id.clone(),
            entries: vec![CreateCliProfileEntry {
                profile_name: "manual-slot".into(),
                api_key_id: key_one_id.clone(),
                auth_mode: Some(ProfileAuthMode::BearerToken),
                model: None,
                overwrite_existing: false,
            }],
            expected_files: overwritten_managed.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(unmanaged_blocked.code(), "CLI_PROFILE_NAME_CONFLICT");

    let before_backups = service.providers.list_backups().unwrap().backups;
    let overwritten_unmanaged = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: conn_id,
            base_url_id: url_id,
            entries: vec![CreateCliProfileEntry {
                profile_name: "manual-slot".into(),
                api_key_id: key_one_id,
                auth_mode: Some(ProfileAuthMode::BearerToken),
                model: None,
                overwrite_existing: true,
            }],
            expected_files: overwritten_managed.fingerprints,
        })
        .await
        .unwrap();
    assert!(
        overwritten_unmanaged
            .cli_bindings
            .contains_key("manual-slot")
    );
    let manual_after = fs::read_to_string(&manual_path).unwrap();
    assert!(manual_after.contains("# keep-this-comment"));
    assert!(manual_after.contains("custom_note = \"yes\""));
    assert!(manual_after.contains("test-key-cf-one-not-real"));

    let backup = service
        .providers
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|item| {
            !before_backups
                .iter()
                .any(|old| old.directory_name == item.directory_name)
        })
        .unwrap();
    assert!(service.restore(&backup.directory_name).await.unwrap());
    assert_eq!(fs::read_to_string(&manual_path).unwrap(), original_manual);
    assert!(
        !service
            .list()
            .unwrap()
            .cli_bindings
            .contains_key("manual-slot")
    );
}

#[tokio::test]
async fn create_cli_profiles_still_rejects_unsafe_model_ids_without_writing() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    let target = paths.codex_home.join("unsafe-slot.config.toml");
    let invalid_models = [
        "-option",
        "model & exit",
        "model;exit",
        "$(whoami)",
        "`echo`",
        "a\nb",
        "%PATH%",
        "model\"name",
    ];

    for model in invalid_models {
        let before = service.list().unwrap().fingerprints;
        let error = service
            .create_cli_profiles(CreateCliProfilesInput {
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                entries: vec![CreateCliProfileEntry {
                    profile_name: "unsafe-slot".into(),
                    api_key_id: profile.api_keys[0].id.clone(),
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    model: Some(model.into()),
                    overwrite_existing: false,
                }],
                expected_files: before.clone(),
            })
            .await
            .unwrap_err();

        assert_eq!(error.code(), "INVALID_MODEL_ID");
        assert_eq!(service.list().unwrap().fingerprints, before);
        assert!(!target.exists());
    }
}

#[tokio::test]
async fn delete_cli_profile_removes_file_and_binding_preserves_env_and_restores_from_backup() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let environment = Arc::new(TestEnvironment::default());
    let mut service = ProviderService::new(paths.clone(), "test").connection_service();
    service.environment = environment.clone();
    let initial = service.list().unwrap();
    let created = service
        .create(CreateConnectionInput {
            name: "DeletableVendor".into(),
            base_url_name: "主地址".into(),
            base_url: "https://deletable.example.test/v1".into(),
            api_key_name: "Key 1".into(),
            api_key: "test-key-del-one-not-real".into(),
            expected_files: initial.fingerprints,
        })
        .await
        .unwrap();
    let profile = created
        .profiles
        .iter()
        .find(|item| item.name == "DeletableVendor")
        .unwrap();
    let conn_id = profile.id.clone();
    let url_id = profile.base_urls[0].id.clone();
    let key_id = profile.api_keys[0].id.clone();

    let after_create = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: conn_id.clone(),
            base_url_id: url_id,
            entries: vec![CreateCliProfileEntry {
                profile_name: "del-slot".into(),
                api_key_id: key_id,
                auth_mode: Some(ProfileAuthMode::EnvKey),
                model: None,
                overwrite_existing: false,
            }],
            expected_files: created.fingerprints,
        })
        .await
        .unwrap();
    let slot_path = paths.codex_home.join("del-slot.config.toml");
    let original_bytes = fs::read(&slot_path).unwrap();
    let env_var = after_create.cli_bindings["del-slot"]
        .variable
        .clone()
        .unwrap();
    // 仍被 CLI Profile 引用时不能删除连接档案
    assert_eq!(
        service
            .delete(&conn_id, after_create.fingerprints.clone())
            .await
            .unwrap_err()
            .code(),
        "CONNECTION_ENTRY_IN_USE"
    );

    let before_backups = service.providers.list_backups().unwrap().backups;
    let after_delete = service
        .delete_cli_profile("del-slot", after_create.fingerprints)
        .await
        .unwrap();
    assert!(!slot_path.exists());
    assert!(!after_delete.cli_bindings.contains_key("del-slot"));
    // 删除 Profile 不移除 Windows 用户环境变量
    assert!(
        environment.user_value(&env_var).unwrap() == UserValue::text("test-key-del-one-not-real")
    );

    // 备份包含 profiles.json，可完整还原被删 Profile 及绑定
    let backup = service
        .providers
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|item| {
            !before_backups
                .iter()
                .any(|old| old.directory_name == item.directory_name)
        })
        .unwrap();
    assert!(
        backup
            .files
            .contains(&crate::models::backup::BackupFileName::Profiles)
    );
    assert!(service.restore(&backup.directory_name).await.unwrap());
    assert_eq!(fs::read(&slot_path).unwrap(), original_bytes);
    assert!(
        service
            .list()
            .unwrap()
            .cli_bindings
            .contains_key("del-slot")
    );

    // 再次删除后释放连接档案引用，此时可安全删除连接档案
    let deleted_again = service
        .delete_cli_profile("del-slot", service.list().unwrap().fingerprints)
        .await
        .unwrap();
    let after_conn_delete = service
        .delete(&conn_id, deleted_again.fingerprints)
        .await
        .unwrap();
    assert!(
        !after_conn_delete
            .profiles
            .iter()
            .any(|item| item.id == conn_id)
    );

    // 删除不存在的 Profile 返回 CLI_PROFILE_NOT_FOUND
    let missing = service
        .delete_cli_profile("never-existed", after_conn_delete.fingerprints.clone())
        .await
        .unwrap_err();
    assert_eq!(missing.code(), "CLI_PROFILE_NOT_FOUND");

    // 删除未受管的独立 *.config.toml：自动备份且可恢复，不改其他配置
    let unmanaged_path = paths.codex_home.join("standalone.config.toml");
    let unmanaged_content = "# standalone\nmodel_provider = \"custom\"\n";
    fs::write(&unmanaged_path, unmanaged_content).unwrap();
    let backups_before_unmanaged = service.providers.list_backups().unwrap().backups;
    service
        .delete_cli_profile("standalone", after_conn_delete.fingerprints)
        .await
        .unwrap();
    assert!(!unmanaged_path.exists());
    let unmanaged_backup = service
        .providers
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|item| {
            !backups_before_unmanaged
                .iter()
                .any(|old| old.directory_name == item.directory_name)
        })
        .unwrap();
    assert!(
        service
            .restore(&unmanaged_backup.directory_name)
            .await
            .unwrap()
    );
    assert_eq!(
        fs::read_to_string(&unmanaged_path).unwrap(),
        unmanaged_content
    );
}
