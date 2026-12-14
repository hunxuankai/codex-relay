use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::user_environment::{
    UserEnvironment, UserValue, test_environment::TestEnvironment,
};
use crate::models::cli_profile::ProfileAuthMode;
use crate::models::connection::*;
use crate::models::provider::{ProviderApiKeyDraft, ProviderBaseUrlDraft};
use crate::services::provider_service::ProviderService;
use std::fs;
use std::sync::Arc;

pub(super) async fn restore_fixture() -> (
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
async fn apply_cli_profile_model_pins_inherited_model_without_overriding_effort() {
    use crate::models::cli_profile::ProfileModelSource;

    let (_root, service, _, _) = restore_fixture().await;
    let paths = service.providers.paths();
    let global = r#"model = "gpt-6.3-astra"
model_reasoning_effort = "max"
[model_providers.custom]
base_url = "https://custom.example.test/v1"
"#;
    let original = "model_provider = \"custom\"\n";
    let profile = paths.codex_home.join("one.config.toml");
    let other = paths.codex_home.join("two.config.toml");
    fs::write(&paths.config_file, global).unwrap();
    fs::write(&profile, original).unwrap();
    fs::write(&other, original).unwrap();

    let cli = service.providers.cli_profile_service();
    let check_profile = |source, effort| {
        let item = cli
            .list()
            .unwrap()
            .profiles
            .into_iter()
            .find(|p| p.name == "one")
            .unwrap();
        assert_eq!(item.model.as_deref(), Some("gpt-6.3-astra"));
        assert_eq!(item.model_source, source);
        assert_eq!(item.reasoning_effort.as_deref(), Some(effort));
        assert_eq!(item.reasoning_effort_source, ProfileModelSource::Default);
    };
    check_profile(ProfileModelSource::Default, "max");
    let saved = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "one".into(),
            action: CliModelOptionsAction::Add,
            model_id: "gpt-6.3-astra".into(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(saved.model_options[0].manual_models, ["gpt-6.3-astra"]);
    assert_eq!(fs::read_to_string(&profile).unwrap(), original);

    service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "one".into(),
            model_id: "gpt-6.3-astra".into(),
            expected_files: saved.fingerprints,
        })
        .await
        .unwrap();
    let doc: toml_edit::DocumentMut = fs::read_to_string(&profile).unwrap().parse().unwrap();
    assert_eq!(doc["model_provider"].as_str(), Some("custom"));
    assert_eq!(doc["model"].as_str(), Some("gpt-6.3-astra"));
    assert!(doc.get("model_reasoning_effort").is_none());
    assert_eq!(fs::read_to_string(&other).unwrap(), original);
    assert_eq!(fs::read_to_string(&paths.config_file).unwrap(), global);
    check_profile(ProfileModelSource::Profile, "max");

    // 模拟用户随后修改全局模型和等级，只有等级跟随变化。
    let mut changed: toml_edit::DocumentMut = global.parse().unwrap();
    changed["model"] = toml_edit::value("gpt-6.2-sol");
    changed["model_reasoning_effort"] = toml_edit::value("high");
    fs::write(&paths.config_file, changed.to_string()).unwrap();
    check_profile(ProfileModelSource::Profile, "high");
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
async fn listing_model_options_ignores_stale_connection_url_and_key_without_writing() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let path = &service.providers.paths().provider_preferences_file;
    let mut preferences: serde_json::Value =
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let ids = (
        &profile.id,
        &profile.base_urls[0].id,
        &profile.api_keys[0].id,
    );
    let missing_id = uuid::Uuid::new_v4().to_string();
    let owners = [
        (ids.0, ids.1, ids.2),
        (&missing_id, ids.1, ids.2),
        (ids.0, &missing_id, ids.2),
        (ids.0, ids.1, &missing_id),
    ];
    preferences["connections"]["modelOptions"] = owners.iter().map(|(connection, url, key)| {
        serde_json::json!({
            "target": { "kind": "connectionKey", "connectionId": connection, "baseUrlId": url, "apiKeyId": key },
            "manualModels": ["saved-model"], "fetchedModels": []
        })
    }).collect();
    let bytes = serde_json::to_vec(&preferences).unwrap();
    fs::write(path, &bytes).unwrap();

    let listed = service.list().unwrap();
    assert_eq!(listed.profiles.len(), 1);
    assert_eq!(listed.model_options.len(), 1);
    assert_eq!(
        listed.model_options[0].target,
        CliModelOptionsTarget::ConnectionKey {
            connection_id: ids.0.clone(),
            base_url_id: ids.1.clone(),
            api_key_id: ids.2.clone(),
        }
    );
    assert!(fs::read(path).unwrap() == bytes);
}

#[tokio::test]
async fn manual_model_options_preserve_legacy_provider_key_projection() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::create_dir_all(&paths.app_data_dir).unwrap();
    fs::write(&paths.config_file, "[model_providers.legacy]\nname = 'Legacy'\nbase_url = 'https://legacy.test/v1'\nwire_api = 'responses'\n").unwrap();
    let secrets = br#"{"version":1,"providers":{"legacy":{"apiKey":"test-key-legacy-not-real"}}}"#;
    fs::write(&paths.providers_file, secrets).unwrap();
    fs::write(paths.codex_home.join("one.config.toml"), "# unlinked\n").unwrap();
    let service = ProviderService::new(paths.clone(), "test").connection_service();
    let before = service.list().unwrap();
    assert_eq!(before.profiles[0].api_keys.len(), 1);

    let after = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "one".into(),
            action: CliModelOptionsAction::Add,
            model_id: "manual-model".into(),
            expected_files: before.fingerprints,
        })
        .await
        .unwrap();

    assert_eq!(after.profiles[0].api_keys, before.profiles[0].api_keys);
    assert_eq!(after.global_bindings, before.global_bindings);
    assert_eq!(after.model_options[0].manual_models, ["manual-model"]);
    assert!(fs::read(&paths.providers_file).unwrap() == secrets);
}

#[tokio::test]
async fn manual_model_options_are_shared_by_the_same_connection_url_and_key() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    fs::write(
        service.providers.paths().codex_home.join("two.config.toml"),
        "# second\n",
    )
    .unwrap();
    for name in ["one", "two"] {
        service
            .bind_cli(BindConnectionInput {
                auth_mode: Some(ProfileAuthMode::BearerToken),
                target: name.into(),
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
    }

    let first = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "one".into(),
            model_id: "manual-model-one".into(),
            action: CliModelOptionsAction::Add,
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(first.model_options.len(), 1);
    assert_eq!(first.model_options[0].manual_models, ["manual-model-one"]);
    assert_eq!(first.model_options[0].fetched_models, Vec::<String>::new());

    let rejected = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "one".into(),
            model_id: "prefix-test-key-restore-not-real".into(),
            action: CliModelOptionsAction::Add,
            expected_files: first.fingerprints.clone(),
        })
        .await;
    assert!(rejected.is_err_and(|error| error.code() == "INVALID_MODEL_ID"));
    assert_eq!(service.list().unwrap().fingerprints, first.fingerprints);

    let second = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "two".into(),
            model_id: "manual-model-two".into(),
            action: CliModelOptionsAction::Add,
            expected_files: first.fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(second.model_options.len(), 1);
    assert_eq!(
        second.model_options[0].manual_models,
        ["manual-model-one", "manual-model-two"]
    );
    assert!(
        fs::read_to_string(service.providers.paths().codex_home.join("one.config.toml"))
            .unwrap()
            .contains("experimental_bearer_token")
    );

    let unlinked = "unlinked";
    fs::write(
        service.providers.paths().codex_home.join("unlinked.config.toml"),
        "model_provider = 'unmanaged'\n[model_providers.unmanaged]\nbase_url = 'https://unlinked.test/v1'\nenv_key = 'UNLINKED_API_KEY'\n",
    )
    .unwrap();
    let manual = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: unlinked.into(),
            model_id: "manual-unlinked-model".into(),
            action: CliModelOptionsAction::Add,
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(manual.model_options.len(), 2);
    assert!(manual.model_options.iter().any(|options| {
        options.target
            == CliModelOptionsTarget::Profile {
                profile_name: unlinked.into(),
            }
            && options.manual_models == ["manual-unlinked-model"]
            && options.fetched_models.is_empty()
    }));
}

#[tokio::test]
async fn fetches_models_only_for_a_bound_profile_and_persists_results_for_its_tuple() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        let mut buffer = [0; 1024];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            request.extend_from_slice(&buffer[..count]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let body = r#"{"data":[{"id":"model-b"},{"id":"model-a"}]}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
        String::from_utf8_lossy(&request).into_owned()
    });
    let base_url = format!("http://{address}/gateway/v1");
    let connection = service
        .save_urls(SaveConnectionUrlsInput {
            connection_id: profile.id.clone(),
            name: profile.name.clone(),
            entries: vec![ProviderBaseUrlDraft {
                id: Some(profile.base_urls[0].id.clone()),
                name: "primary".into(),
                url: base_url,
            }],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let error = service
        .fetch_cli_profile_models(
            FetchCliProfileModelsInput {
                profile_name: "one".into(),
                use_proxy: false,
                expected_files: connection.fingerprints,
            },
            || Ok(()),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROFILE_CONNECTION_REQUIRED");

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
    let profile_path = service.providers.paths().codex_home.join("one.config.toml");
    let profile_before = fs::read(&profile_path).unwrap();
    let bound = service.list().unwrap();
    let manual = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "one".into(),
            model_id: "manual-model".into(),
            action: CliModelOptionsAction::Add,
            expected_files: bound.fingerprints,
        })
        .await
        .unwrap();
    let fetched = service
        .fetch_cli_profile_models(
            FetchCliProfileModelsInput {
                profile_name: "one".into(),
                use_proxy: false,
                expected_files: manual.fingerprints,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(fetched.model_options.len(), 1);
    assert_eq!(fetched.model_options[0].manual_models, ["manual-model"]);
    assert_eq!(
        fetched.model_options[0].fetched_models,
        ["model-a", "model-b"]
    );
    let request = server.join().unwrap();
    assert!(request.starts_with("GET /gateway/v1/models HTTP/1.1"));
    assert!(
        request
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key-restore-not-real")
    );
    assert_eq!(fs::read(profile_path).unwrap(), profile_before);
    assert!(
        !serde_json::to_string(&fetched)
            .unwrap()
            .contains("test-key-restore-not-real")
    );
}

#[tokio::test]
async fn changed_profile_during_models_request_rejects_response_without_overwriting_it() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (request_seen, request_ready) = std::sync::mpsc::channel::<Result<(), String>>();
    let (release_response, response_released) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        let mut buffer = [0; 1024];
        loop {
            let count = match stream.read(&mut buffer) {
                Ok(count) if count > 0 => count,
                Ok(_) => panic!("mock client closed before sending request headers"),
                Err(error) => {
                    let _ = request_seen.send(Err(error.to_string()));
                    return;
                }
            };
            request.extend_from_slice(&buffer[..count]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        request_seen.send(Ok(())).unwrap();
        response_released.recv().unwrap();
        let body = r#"{"data":[{"id":"stale-model"}]}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    });
    let connected = service
        .save_urls(SaveConnectionUrlsInput {
            connection_id: profile.id.clone(),
            name: profile.name.clone(),
            entries: vec![ProviderBaseUrlDraft {
                id: Some(profile.base_urls[0].id.clone()),
                name: "primary".into(),
                url: format!("http://{address}/v1"),
            }],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::BearerToken),
            target: "one".into(),
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: connected.fingerprints,
        })
        .await
        .unwrap();
    let baseline = service.list().unwrap();
    let profile_path = service.providers.paths().codex_home.join("one.config.toml");
    let before = fs::read_to_string(&profile_path).unwrap();
    let fetch_service = service.clone();
    let fetch = tokio::spawn(async move {
        fetch_service
            .fetch_cli_profile_models(
                FetchCliProfileModelsInput {
                    profile_name: "one".into(),
                    use_proxy: false,
                    expected_files: baseline.fingerprints,
                },
                || Ok(()),
            )
            .await
    });
    let request_event = tokio::task::spawn_blocking(move || {
        request_ready.recv_timeout(std::time::Duration::from_secs(10))
    })
    .await
    .unwrap();
    match request_event {
        Ok(Ok(())) => (),
        Ok(Err(server_error)) => panic!("mock server failed reading request: {server_error}"),
        Err(wait_error) => {
            let error = fetch.await.unwrap().unwrap_err();
            panic!(
                "fetch stopped before the mock request ({wait_error}): {}",
                error.code()
            );
        }
    }
    fs::write(&profile_path, format!("{before}\nmodel = 'raced-model'\n")).unwrap();
    release_response.send(()).unwrap();
    let error = fetch.await.unwrap().unwrap_err();
    assert_eq!(error.code(), "EXTERNAL_MODIFICATION_CONFLICT");
    assert!(
        fs::read_to_string(&profile_path)
            .unwrap()
            .contains("raced-model")
    );
    assert!(service.list().unwrap().model_options.is_empty());
    server.join().unwrap();
}

#[tokio::test]
async fn model_options_clear_for_changed_url_or_key_values_but_survive_renames() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    fs::write(
        service.providers.paths().codex_home.join("two.config.toml"),
        "# second\n",
    )
    .unwrap();
    let urls = service
        .save_urls(SaveConnectionUrlsInput {
            connection_id: profile.id.clone(),
            name: profile.name.clone(),
            entries: vec![
                ProviderBaseUrlDraft {
                    id: Some(profile.base_urls[0].id.clone()),
                    name: "primary".into(),
                    url: "https://shared.test/v1".into(),
                },
                ProviderBaseUrlDraft {
                    id: None,
                    name: "secondary".into(),
                    url: "https://secondary.test/v1".into(),
                },
            ],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let secondary_url = urls.profiles[0].base_urls[1].id.clone();
    let keys = service
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "main".into(),
                    api_key: "test-key-restore-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: None,
                    name: "secondary".into(),
                    api_key: "test-key-secondary-not-real".into(),
                },
            ],
            expected_files: urls.fingerprints,
        })
        .await
        .unwrap();
    let secondary_key = keys.profiles[0].api_keys[1].id.clone();
    for (name, url_id, key_id) in [
        (
            "one",
            profile.base_urls[0].id.clone(),
            profile.api_keys[0].id.clone(),
        ),
        ("two", secondary_url.clone(), secondary_key.clone()),
    ] {
        service
            .bind_cli(BindConnectionInput {
                auth_mode: Some(ProfileAuthMode::BearerToken),
                target: name.into(),
                connection_id: profile.id.clone(),
                base_url_id: url_id,
                api_key_id: key_id,
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
        service
            .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
                profile_name: name.into(),
                model_id: format!("model-{name}"),
                action: CliModelOptionsAction::Add,
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
    }

    let renamed = service
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "renamed-main".into(),
                    api_key: "test-key-restore-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: Some(secondary_key.clone()),
                    name: "secondary".into(),
                    api_key: "test-key-secondary-not-real".into(),
                },
            ],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(renamed.model_options.len(), 2);

    let changed_key = service
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "renamed-main".into(),
                    api_key: "test-key-primary-changed-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: Some(secondary_key.clone()),
                    name: "secondary".into(),
                    api_key: "test-key-secondary-not-real".into(),
                },
            ],
            expected_files: renamed.fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(changed_key.model_options.len(), 1);
    assert!(matches!(
        changed_key.model_options[0].target,
        CliModelOptionsTarget::ConnectionKey { ref api_key_id, .. } if api_key_id == &secondary_key
    ));

    let refilled = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "one".into(),
            model_id: "model-one".into(),
            action: CliModelOptionsAction::Add,
            expected_files: changed_key.fingerprints,
        })
        .await
        .unwrap();
    let changed_url = service
        .save_urls(SaveConnectionUrlsInput {
            connection_id: profile.id.clone(),
            name: profile.name.clone(),
            entries: vec![
                ProviderBaseUrlDraft {
                    id: Some(profile.base_urls[0].id.clone()),
                    name: "primary".into(),
                    url: "https://shared.test/v1".into(),
                },
                ProviderBaseUrlDraft {
                    id: Some(secondary_url.clone()),
                    name: "secondary".into(),
                    url: "https://secondary-updated.test/v1".into(),
                },
            ],
            expected_files: refilled.fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(changed_url.model_options.len(), 1);
    assert!(matches!(
        changed_url.model_options[0].target,
        CliModelOptionsTarget::ConnectionKey { ref api_key_id, ref base_url_id, .. }
            if api_key_id == &profile.api_keys[0].id && base_url_id == &profile.base_urls[0].id
    ));
}

#[tokio::test]
async fn model_options_cleanup_follows_profile_binding_and_connection_lifecycle() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    fs::write(
        service.providers.paths().codex_home.join("unlinked.config.toml"),
        "model_provider = 'unmanaged'\n[model_providers.unmanaged]\nbase_url = 'https://unlinked.test/v1'\nenv_key = 'UNLINKED_API_KEY'\n",
    )
    .unwrap();
    let unlinked = service
        .update_cli_profile_model_options(UpdateCliProfileModelOptionsInput {
            profile_name: "unlinked".into(),
            model_id: "unlinked-model".into(),
            action: CliModelOptionsAction::Add,
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    assert!(unlinked.model_options.iter().any(|options| {
        options.target
            == CliModelOptionsTarget::Profile {
                profile_name: "unlinked".into(),
            }
    }));

    let linked = service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::BearerToken),
            target: "unlinked".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: unlinked.fingerprints,
        })
        .await
        .unwrap();
    assert!(!linked.model_options.iter().any(|options| {
        options.target
            == CliModelOptionsTarget::Profile {
                profile_name: "unlinked".into(),
            }
    }));

    let mut state =
        super::connection_state::ConnectionState::load(service.providers.paths()).unwrap();
    state
        .preferences
        .connections
        .model_options
        .push(SavedCliModelOptions {
            target: CliModelOptionsTarget::ConnectionKey {
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
            },
            manual_models: vec!["connection-model".into()],
            fetched_models: Vec::new(),
            fetched_at: None,
        });
    fs::write(
        &service.providers.paths().provider_preferences_file,
        super::provider_preference_service::serialize_store(&state.preferences).unwrap(),
    )
    .unwrap();
    service
        .delete_cli_profile("unlinked", service.list().unwrap().fingerprints)
        .await
        .unwrap();
    service
        .delete(&profile.id, service.list().unwrap().fingerprints)
        .await
        .unwrap();
    let deleted =
        super::connection_state::ConnectionState::load(service.providers.paths()).unwrap();
    assert!(deleted.preferences.connections.model_options.is_empty());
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

#[tokio::test]
async fn apply_cli_profile_model_updates_toml_syncs_intact_binding_and_supports_backup_restore() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    let bound_path = paths.codex_home.join("one.config.toml");
    let initial_bound = "# keep header comment\ncustom_flag = true\nmodel_provider = \"old\"\n[model_providers.old]\nbase_url = \"https://old.example.test/v1\"\n";
    fs::write(&bound_path, initial_bound).unwrap();

    let bound = service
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
    let before_apply_bytes = fs::read(&bound_path).unwrap();
    let backups_before = service.providers.list_backups().unwrap().backups;

    // 1. 已绑定且未漂移 Profile：更新 model、保留未知字段、同步 profile_sha256 保持 Matched
    let applied = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "one".into(),
            model_id: "vendor/gpt-6.2:stable".into(),
            expected_files: bound.fingerprints,
        })
        .await
        .unwrap();
    let updated_text = fs::read_to_string(&bound_path).unwrap();
    assert!(updated_text.contains("# keep header comment"));
    assert!(updated_text.contains("custom_flag = true"));
    assert!(updated_text.contains("model = \"vendor/gpt-6.2:stable\""));
    let ref_state = applied
        .reference_states
        .iter()
        .find(|row| row.scope == ConnectionReferenceScope::Cli && row.target == "one")
        .unwrap();
    assert_eq!(ref_state.status, ConnectionReferenceStatus::Matched);
    assert_eq!(
        applied.cli_bindings["one"].profile_sha256.as_deref(),
        Some(super::connection_state::digest(updated_text.as_bytes()).as_str())
    );

    // 通过动态备份可完整回滚到应用前的精确字节
    let backup = service
        .providers
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|item| {
            !backups_before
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
    assert_eq!(fs::read(&bound_path).unwrap(), before_apply_bytes);

    // 2. 已绑定但已有外部漂移的 Profile：仅更新 model，保留外部编辑且不伪造 Matched 指纹
    let after_restore = service.list().unwrap();
    let original_sha = after_restore.cli_bindings["one"].profile_sha256.clone();
    let externally_edited = format!(
        "{}\n# edited in notepad\nmodel_reasoning_effort = \"high\"\n",
        String::from_utf8(before_apply_bytes).unwrap()
    );
    fs::write(&bound_path, &externally_edited).unwrap();
    let drifted = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "one".into(),
            model_id: "gpt-6.3-astra".into(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let drifted_text = fs::read_to_string(&bound_path).unwrap();
    assert!(drifted_text.contains("# edited in notepad"));
    assert!(drifted_text.contains("model_reasoning_effort = \"high\""));
    assert!(drifted_text.contains("model = \"gpt-6.3-astra\""));
    assert_eq!(drifted.cli_bindings["one"].profile_sha256, original_sha);
    let drifted_ref = drifted
        .reference_states
        .iter()
        .find(|row| row.scope == ConnectionReferenceScope::Cli && row.target == "one")
        .unwrap();
    assert_eq!(drifted_ref.status, ConnectionReferenceStatus::Modified);

    // 3. 未绑定 Profile：仅修改顶层 model，不生成多余绑定
    let unlinked_path = paths.codex_home.join("standalone.config.toml");
    fs::write(
        &unlinked_path,
        "# standalone\nmodel = \"old-model\"\nmodel_provider = \"custom\"\n",
    )
    .unwrap();
    let after_unlinked = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "standalone".into(),
            model_id: "new-standalone-model".into(),
            expected_files: drifted.fingerprints,
        })
        .await
        .unwrap();
    let unlinked_text = fs::read_to_string(&unlinked_path).unwrap();
    assert!(unlinked_text.contains("# standalone"));
    assert!(unlinked_text.contains("model = \"new-standalone-model\""));
    assert!(!unlinked_text.contains("old-model"));
    assert!(!after_unlinked.cli_bindings.contains_key("standalone"));
}

#[tokio::test]
async fn apply_cli_profile_model_rejects_invalid_inputs_secrets_and_broken_toml_without_writing() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    let target = paths.codex_home.join("guarded.config.toml");
    fs::write(
        &target,
        "model_provider = \"vendor\"\n[model_providers.vendor]\nbase_url = \"https://vendor.example.test/v1\"\nexperimental_bearer_token = \"test-key-inline-secret-not-real\"\n",
    )
    .unwrap();
    let broken = paths.codex_home.join("broken.config.toml");
    fs::write(&broken, "[model_providers\n").unwrap();
    fs::create_dir(paths.codex_home.join("dir-profile.config.toml")).unwrap();

    let bound = service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::BearerToken),
            target: "guarded".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let before_bytes = fs::read(&target).unwrap();
    let backups_before = service.providers.list_backups().unwrap().backups.len();

    // 非法 Profile 名称
    let bad_name = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "../outside".into(),
            model_id: "gpt-6.2-astra".into(),
            expected_files: bound.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(bad_name.code(), "INVALID_CLI_PROFILE_NAME");

    // 非法模型 ID 与含凭据模型 ID
    for model_id in [
        "",
        "-flag",
        "model;exit",
        "test-key-restore-not-real",
        "prefix-test-key-restore-not-real",
    ] {
        let err = service
            .apply_cli_profile_model(ApplyCliProfileModelInput {
                profile_name: "guarded".into(),
                model_id: model_id.into(),
                expected_files: bound.fingerprints.clone(),
            })
            .await
            .unwrap_err();
        assert_eq!(err.code(), "INVALID_MODEL_ID");
    }

    // 未绑定但含内联 Token 的模型 ID 同样拒绝
    let unlinked_secret = paths.codex_home.join("secret-inline.config.toml");
    fs::write(
        &unlinked_secret,
        "model_provider = \"vendor\"\n[model_providers.vendor]\nbase_url = \"https://vendor.example.test/v1\"\nexperimental_bearer_token = \"test-key-inline-secret-not-real\"\n",
    )
    .unwrap();
    let inline_err = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "secret-inline".into(),
            model_id: "test-key-inline-secret-not-real".into(),
            expected_files: bound.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(inline_err.code(), "INVALID_MODEL_ID");

    // 缺失文件
    let missing = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "does-not-exist".into(),
            model_id: "gpt-6.2-astra".into(),
            expected_files: bound.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(missing.code(), "CLI_PROFILE_NOT_FOUND");

    // 目录伪装
    let unsafe_dir = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "dir-profile".into(),
            model_id: "gpt-6.2-astra".into(),
            expected_files: bound.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(unsafe_dir.code(), "UNSAFE_PROFILE_PATH");

    // 损坏 TOML 不覆写、不建备份
    let parse_err = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "broken".into(),
            model_id: "gpt-6.2-astra".into(),
            expected_files: bound.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(parse_err.code(), "INVALID_CONFIG_TOML");
    assert_eq!(fs::read_to_string(&broken).unwrap(), "[model_providers\n");

    // 过期指纹冲突
    let mut stale = bound.fingerprints.clone();
    stale.preferences.sha256 = Some("stale-hash".into());
    let conflict = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "guarded".into(),
            model_id: "gpt-6.2-astra".into(),
            expected_files: stale,
        })
        .await
        .unwrap_err();
    assert_eq!(conflict.code(), "EXTERNAL_MODIFICATION_CONFLICT");

    assert_eq!(fs::read(&target).unwrap(), before_bytes);
    assert_eq!(
        service.providers.list_backups().unwrap().backups.len(),
        backups_before
    );
}

#[tokio::test]
async fn apply_cli_profile_model_preserves_legacy_provider_key_projection() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::create_dir_all(&paths.app_data_dir).unwrap();
    fs::write(
        &paths.config_file,
        "[model_providers.legacy]\nname = 'Legacy'\nbase_url = 'https://legacy.test/v1'\nwire_api = 'responses'\n",
    )
    .unwrap();
    let secrets = br#"{"version":1,"providers":{"legacy":{"apiKey":"test-key-legacy-not-real"}}}"#;
    fs::write(&paths.providers_file, secrets).unwrap();
    let profile_path = paths.codex_home.join("one.config.toml");
    fs::write(&profile_path, "# unlinked\n").unwrap();
    let service = ProviderService::new(paths.clone(), "test").connection_service();
    let before = service.list().unwrap();
    assert_eq!(before.profiles[0].api_keys.len(), 1);

    let after = service
        .apply_cli_profile_model(ApplyCliProfileModelInput {
            profile_name: "one".into(),
            model_id: "gpt-6.2-astra".into(),
            expected_files: before.fingerprints,
        })
        .await
        .unwrap();

    assert_eq!(after.profiles[0].api_keys, before.profiles[0].api_keys);
    assert_eq!(after.global_bindings, before.global_bindings);
    assert_eq!(fs::read(&paths.providers_file).unwrap(), secrets);
    assert!(
        fs::read_to_string(&profile_path)
            .unwrap()
            .contains("model = \"gpt-6.2-astra\"")
    );
}

#[tokio::test]
async fn apply_cli_profile_reasoning_effort_updates_clears_syncs_binding_and_supports_restore() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    let bound_path = paths.codex_home.join("one.config.toml");
    let initial_bound = "# keep header comment\ncustom_flag = true\nmodel = \"gpt-6.3-astra\"\nmodel_provider = \"old\"\n[model_providers.old]\nbase_url = \"https://old.example.test/v1\"\n";
    fs::write(&bound_path, initial_bound).unwrap();

    let bound = service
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
    let before_apply_bytes = fs::read(&bound_path).unwrap();
    let backups_before = service.providers.list_backups().unwrap().backups;

    // 1. 已绑定且未漂移 Profile：设置推理等级、保留未知字段与注释、同步 profile_sha256 保持 Matched
    let applied = service
        .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
            profile_name: "one".into(),
            reasoning_effort: Some("high".into()),
            expected_files: bound.fingerprints,
        })
        .await
        .unwrap();
    let updated_text = fs::read_to_string(&bound_path).unwrap();
    assert!(updated_text.contains("# keep header comment"));
    assert!(updated_text.contains("custom_flag = true"));
    assert!(updated_text.contains("model = \"gpt-6.3-astra\""));
    assert!(updated_text.contains("model_reasoning_effort = \"high\""));
    let ref_state = applied
        .reference_states
        .iter()
        .find(|row| row.scope == ConnectionReferenceScope::Cli && row.target == "one")
        .unwrap();
    assert_eq!(ref_state.status, ConnectionReferenceStatus::Matched);
    assert_eq!(
        applied.cli_bindings["one"].profile_sha256.as_deref(),
        Some(super::connection_state::digest(updated_text.as_bytes()).as_str())
    );
    let backup_before_apply = service
        .providers
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|item| {
            !backups_before
                .iter()
                .any(|old| old.directory_name == item.directory_name)
        })
        .unwrap();

    // 2. 支持清空为 None（移除 model_reasoning_effort 恢复继承全局默认），且继续同步未漂移指纹
    let cleared = service
        .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
            profile_name: "one".into(),
            reasoning_effort: None,
            expected_files: applied.fingerprints,
        })
        .await
        .unwrap();
    let cleared_text = fs::read_to_string(&bound_path).unwrap();
    assert!(!cleared_text.contains("model_reasoning_effort"));
    assert!(cleared_text.contains("# keep header comment"));
    assert_eq!(
        cleared.cli_bindings["one"].profile_sha256.as_deref(),
        Some(super::connection_state::digest(cleared_text.as_bytes()).as_str())
    );

    // 通过动态备份可完整回滚到首次应用前的精确字节
    assert!(
        backup_before_apply
            .files
            .contains(&crate::models::backup::BackupFileName::Profiles)
    );
    assert!(
        service
            .restore(&backup_before_apply.directory_name)
            .await
            .unwrap()
    );
    assert_eq!(fs::read(&bound_path).unwrap(), before_apply_bytes);

    // 3. 已外部漂移的绑定：仅更新 model_reasoning_effort，不伪造 Matched 指纹
    let after_restore = service.list().unwrap();
    let original_sha = after_restore.cli_bindings["one"].profile_sha256.clone();
    let externally_edited = format!(
        "{}\n# manual edit\n",
        String::from_utf8(before_apply_bytes).unwrap()
    );
    fs::write(&bound_path, &externally_edited).unwrap();
    let drifted = service
        .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
            profile_name: "one".into(),
            reasoning_effort: Some("xhigh".into()),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let drifted_text = fs::read_to_string(&bound_path).unwrap();
    assert!(drifted_text.contains("# manual edit"));
    assert!(drifted_text.contains("model_reasoning_effort = \"xhigh\""));
    assert_eq!(drifted.cli_bindings["one"].profile_sha256, original_sha);
    let drifted_ref = drifted
        .reference_states
        .iter()
        .find(|row| row.scope == ConnectionReferenceScope::Cli && row.target == "one")
        .unwrap();
    assert_eq!(drifted_ref.status, ConnectionReferenceStatus::Modified);

    // 4. 非法等级、非法名称、损坏 TOML、缺失 Profile 与过期指纹均拒绝且不写入
    let backups_before_errors = service.providers.list_backups().unwrap().backups.len();
    let before_err_bytes = fs::read(&bound_path).unwrap();
    for bad_effort in ["", "HIGH", "extreme", "test-key-secret-not-real"] {
        let error = service
            .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
                profile_name: "one".into(),
                reasoning_effort: Some(bad_effort.into()),
                expected_files: drifted.fingerprints.clone(),
            })
            .await
            .unwrap_err();
        assert_eq!(error.code(), "INVALID_MODEL_REASONING_EFFORT");
    }
    let bad_name = service
        .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
            profile_name: "../escape".into(),
            reasoning_effort: Some("low".into()),
            expected_files: drifted.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(bad_name.code(), "INVALID_CLI_PROFILE_NAME");

    let missing = service
        .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
            profile_name: "missing".into(),
            reasoning_effort: Some("low".into()),
            expected_files: drifted.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(missing.code(), "CLI_PROFILE_NOT_FOUND");

    let broken = paths.codex_home.join("broken.config.toml");
    fs::write(&broken, "[model_providers\n").unwrap();
    let parse_err = service
        .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
            profile_name: "broken".into(),
            reasoning_effort: Some("low".into()),
            expected_files: drifted.fingerprints.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(parse_err.code(), "INVALID_CONFIG_TOML");

    let mut stale = drifted.fingerprints.clone();
    stale.preferences.sha256 = Some("stale-hash".into());
    let conflict = service
        .apply_cli_profile_reasoning_effort(ApplyCliProfileReasoningEffortInput {
            profile_name: "one".into(),
            reasoning_effort: Some("low".into()),
            expected_files: stale,
        })
        .await
        .unwrap_err();
    assert_eq!(conflict.code(), "EXTERNAL_MODIFICATION_CONFLICT");

    assert_eq!(fs::read(&bound_path).unwrap(), before_err_bytes);
    assert_eq!(
        service.providers.list_backups().unwrap().backups.len(),
        backups_before_errors
    );
}

#[tokio::test]
async fn deleting_cli_profile_and_connection_cleans_saved_cli_profile_orders() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    let cli_service = service.providers.cli_profile_service();

    // 创建两个 CLI Profile，分别保存 Profile 顺序与分组顺序
    let created = service
        .create_cli_profiles(CreateCliProfilesInput {
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            entries: vec![
                CreateCliProfileEntry {
                    profile_name: "slot-a".into(),
                    api_key_id: profile.api_keys[0].id.clone(),
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    model: None,
                    overwrite_existing: false,
                },
                CreateCliProfileEntry {
                    profile_name: "slot-b".into(),
                    api_key_id: profile.api_keys[0].id.clone(),
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    model: None,
                    overwrite_existing: false,
                },
            ],
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let _ = created;
    fs::write(
        paths.codex_home.join("solo.config.toml"),
        "model_provider = \"vendor\"\n[model_providers.vendor]\nbase_url = \"https://vendor.example.test/v1\"\nexperimental_bearer_token = \"test-key-solo-not-real\"\n",
    )
    .unwrap();

    let listed = cli_service.list().unwrap();
    let group_id = format!("connection:{}", profile.id);
    cli_service
        .reorder(crate::models::cli_profile::ReorderCliProfilesInput {
            profile_names: Some(vec![
                "slot-b".into(),
                "slot-a".into(),
                "solo".into(),
                "one".into(),
            ]),
            group_order: Some(vec!["unlinked".into(), group_id.clone()]),
            expected_files: listed.fingerprints,
        })
        .await
        .unwrap();

    // 删除 slot-a 与 slot-b 后 cli_profile_order 自动清理
    service
        .delete_cli_profile("slot-a", service.list().unwrap().fingerprints)
        .await
        .unwrap();
    service
        .delete_cli_profile("slot-b", service.list().unwrap().fingerprints)
        .await
        .unwrap();
    let prefs_after_cli_delete =
        crate::services::provider_preference_service::ProviderPreferenceService::new(
            paths.provider_preferences_file.clone(),
        )
        .load()
        .unwrap();
    assert_eq!(prefs_after_cli_delete.cli_profile_order, ["solo", "one"]);

    // 删除连接档案后 cli_profile_group_order 中对应 connection:<id> 自动清理
    service
        .delete(&profile.id, service.list().unwrap().fingerprints)
        .await
        .unwrap();
    let prefs_after_conn_delete =
        crate::services::provider_preference_service::ProviderPreferenceService::new(
            paths.provider_preferences_file.clone(),
        )
        .load()
        .unwrap();
    assert_eq!(
        prefs_after_conn_delete.cli_profile_group_order,
        ["unlinked"]
    );
}
