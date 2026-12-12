use crate::infrastructure::user_environment::UserValue;
use crate::models::cli_profile::ProfileAuthMode;
use crate::models::connection::*;
use crate::models::provider::ProviderApiKeyDraft;
use crate::services::provider_service::ProviderService;
use std::fs;
use std::sync::Arc;

use super::connection_service_tests::restore_fixture;

#[tokio::test]
async fn reference_display_names_do_not_echo_a_bound_key() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths();
    fs::write(&paths.config_file, "[model_providers.global]\nname='Safe'\nbase_url='https://shared.test/v1'\nwire_api='responses'\n").unwrap();
    service
        .bind_global(BindConnectionInput {
            target: "global".into(),
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: None,
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    fs::write(&paths.config_file, "[model_providers.global]\nname='Label test-key-restore-not-real'\nbase_url='https://shared.test/v1'\nwire_api='responses'\n").unwrap();
    let list = service.list().unwrap();
    assert!(
        !serde_json::to_string(&list)
            .unwrap()
            .contains("test-key-restore-not-real")
    );
    let row = list
        .reference_states
        .iter()
        .find(|row| row.target == "global")
        .unwrap();
    let prepared = service
        .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
            scope: row.scope,
            target: row.target.clone(),
            observation: row.observation.clone(),
            expected_files: list.fingerprints,
        })
        .unwrap();
    assert!(
        !serde_json::to_string(&prepared)
            .unwrap()
            .contains("test-key-restore-not-real")
    );
}

#[tokio::test]
async fn reference_cleanup_keeps_legacy_projection_paired_and_rejects_expired_sessions() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    service
        .bind_cli(BindConnectionInput {
            target: "one".into(),
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: Some(ProfileAuthMode::EnvKey),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let paths = service.providers.paths();
    fs::remove_file(paths.codex_home.join("one.config.toml")).unwrap();
    fs::write(&paths.config_file, "[model_providers.legacy]\nname='Legacy'\nbase_url='https://legacy.example.test/v1'\nwire_api='responses'\n").unwrap();
    let mut secrets: serde_json::Value =
        serde_json::from_slice(&fs::read(&paths.providers_file).unwrap()).unwrap();
    secrets["providers"]["legacy"] = serde_json::json!({"apiKeys":[{"id":"legacy-default","name":"旧命名 Key","apiKey":"test-key-legacy-cleanup-not-real"}],"selectedApiKeyId":"legacy-default"});
    let original_secrets = serde_json::to_vec_pretty(&secrets).unwrap();
    fs::write(&paths.providers_file, &original_secrets).unwrap();
    let mut prefs: serde_json::Value =
        serde_json::from_slice(&fs::read(&paths.provider_preferences_file).unwrap()).unwrap();
    prefs["version"] = serde_json::json!(5);
    prefs["connections"]["cliBindings"]["one"]
        .as_object_mut()
        .unwrap()
        .remove("authMode");
    fs::write(
        &paths.provider_preferences_file,
        serde_json::to_vec_pretty(&prefs).unwrap(),
    )
    .unwrap();
    let prepare = || {
        service
            .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
                scope: ConnectionReferenceScope::Cli,
                target: "one".into(),
                observation: "missing".into(),
                expected_files: service.list().unwrap().fingerprints,
            })
            .unwrap()
    };
    let expired = prepare();
    service
        .providers
        .reference_repairs
        .lock()
        .unwrap()
        .get_mut(&expired.repair_token)
        .unwrap()
        .opened = std::time::Instant::now() - std::time::Duration::from_secs(301);
    let before = fs::read(&paths.provider_preferences_file).unwrap();
    let backups = service.providers.list_backups().unwrap().backups.len();
    assert!(
        service
            .clear_missing_reference(&expired.repair_token)
            .await
            .is_err_and(|error| error.code() == "CONNECTION_REPAIR_EXPIRED")
    );
    assert_eq!(fs::read(&paths.provider_preferences_file).unwrap(), before);
    assert_eq!(
        service.providers.list_backups().unwrap().backups.len(),
        backups
    );
    let lease = prepare();
    let list = service
        .clear_missing_reference(&lease.repair_token)
        .await
        .unwrap();
    assert_eq!(fs::read(&paths.providers_file).unwrap(), original_secrets);
    assert_eq!(
        list.profiles
            .iter()
            .find(|profile| profile.id == "legacy")
            .unwrap()
            .api_keys[0]
            .name,
        "旧命名 Key"
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(&paths.provider_preferences_file).unwrap()).unwrap();
    assert!(saved["connections"]["profiles"].get("legacy").is_none());
    assert!(
        saved["connections"]["globalBindings"]
            .get("legacy")
            .is_none()
    );
    assert!(!list.cli_bindings.contains_key("one"));
}

#[tokio::test]
async fn reference_rebind_matching_runtime_only_accepts_the_new_fingerprint() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    service
        .bind_cli(BindConnectionInput {
            target: "one".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: Some(ProfileAuthMode::BearerToken),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let path = service.providers.paths().codex_home.join("one.config.toml");
    let reformatted = format!(
        "{}\n# external formatting only\n",
        fs::read_to_string(&path).unwrap().replace('"', "'")
    );
    fs::write(&path, &reformatted).unwrap();
    let list = service.list().unwrap();
    let row = list
        .reference_states
        .iter()
        .find(|row| row.target == "one")
        .unwrap();
    assert_eq!(row.status, ConnectionReferenceStatus::Modified);
    let lease = service
        .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
            scope: row.scope,
            target: row.target.clone(),
            observation: row.observation.clone(),
            expected_files: list.fingerprints,
        })
        .unwrap();
    let after = service
        .rebind_reference(RebindConnectionReferenceInput {
            repair_token: lease.repair_token,
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: Some(ProfileAuthMode::BearerToken),
        })
        .await
        .unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), reformatted);
    assert_eq!(
        after
            .reference_states
            .iter()
            .find(|row| row.target == "one")
            .unwrap()
            .status,
        ConnectionReferenceStatus::Matched
    );
}

#[tokio::test]
async fn reference_list_rejects_catalog_and_target_from_different_observations() {
    use crate::error::AppError;
    use crate::infrastructure::user_environment::{
        UserEnvironment, UserEnvironmentTransaction, test_environment::TestEnvironment,
    };
    use std::sync::Mutex;
    struct RewriteDuringRead {
        inner: Arc<TestEnvironment>,
        path: std::path::PathBuf,
        replacement: Mutex<Option<Vec<u8>>>,
    }
    impl UserEnvironment for RewriteDuringRead {
        fn user_value(&self, name: &str) -> Result<UserValue, AppError> {
            if let Some(bytes) = self.replacement.lock().unwrap().take() {
                fs::write(&self.path, bytes).unwrap();
            }
            self.inner.user_value(name)
        }
        fn system_has_value(&self, name: &str) -> Result<bool, AppError> {
            self.inner.system_has_value(name)
        }
        fn process_has_value(&self, name: &str) -> Result<bool, AppError> {
            self.inner.process_has_value(name)
        }
        fn begin(&self) -> Result<Box<dyn UserEnvironmentTransaction + '_>, AppError> {
            self.inner.begin()
        }
        fn notify_changed(&self) -> bool {
            self.inner.notify_changed()
        }
    }
    let (_root, mut service, environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    for name in ["one", "two"] {
        fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            "# initial\n",
        )
        .unwrap();
        service
            .bind_cli(BindConnectionInput {
                target: name.into(),
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
                auth_mode: Some(ProfileAuthMode::EnvKey),
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
    }
    service.environment = Arc::new(RewriteDuringRead {
        inner: environment, path: paths.codex_home.join("two.config.toml"),
        replacement: Mutex::new(Some(b"model_provider='external'\n[model_providers.external]\nbase_url='https://shared.test/v1'\nwire_api='responses'\nexperimental_bearer_token='test-key-external-not-real'\n".to_vec())),
    });
    let before = super::connection_state::fingerprints(&paths).unwrap();
    let list = service.list().unwrap();
    let row = list
        .reference_states
        .iter()
        .find(|row| row.target == "two")
        .unwrap();
    assert_eq!(row.status, ConnectionReferenceStatus::Unavailable);
    assert!(
        row.reasons
            .iter()
            .any(|reason| reason == "targetChangedDuringRead")
    );
    assert_eq!(
        super::connection_state::fingerprints(&paths).unwrap(),
        before
    );
}

#[tokio::test]
async fn reference_global_alternative_auth_is_unavailable_and_cannot_be_rebound() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths();
    let base = "[model_providers.global]\nname='Global'\nbase_url='https://shared.test/v1'\nwire_api='responses'\n";
    fs::write(&paths.config_file, base).unwrap();
    service
        .bind_global(BindConnectionInput {
            auth_mode: None,
            target: "global".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let backups = service.providers.list_backups().unwrap().backups.len();
    for alternative in [
        "env_key='EXTERNAL_API_KEY'\n",
        "experimental_bearer_token='test-key-global-external-not-real'\n",
        "requires_openai_auth=false\n",
        "http_headers={Authorization='test-key-global-header-not-real'}\n",
    ] {
        fs::write(&paths.config_file, format!("{base}{alternative}")).unwrap();
        let list = service.list().unwrap();
        let row = list
            .reference_states
            .iter()
            .find(|row| row.scope == ConnectionReferenceScope::Global)
            .unwrap();
        assert_eq!(row.status, ConnectionReferenceStatus::Unavailable);
        assert!(
            row.reasons
                .iter()
                .any(|reason| reason == "unsupportedConfiguration")
        );
        assert!(
            service
                .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
                    scope: row.scope,
                    target: row.target.clone(),
                    observation: row.observation.clone(),
                    expected_files: list.fingerprints,
                })
                .is_err()
        );
    }
    assert_eq!(
        service.providers.list_backups().unwrap().backups.len(),
        backups
    );
}

#[tokio::test]
async fn reference_list_distinguishes_missing_targets_and_changed_auth_without_writing() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths();
    fs::write(&paths.config_file, "[model_providers.gone]\nname='Gone'\nbase_url='https://shared.test/v1'\nwire_api='responses'\n").unwrap();
    service
        .bind_global(BindConnectionInput {
            auth_mode: None,
            target: "gone".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    for name in ["one", "missing"] {
        fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            "# original\n",
        )
        .unwrap();
        service
            .bind_cli(BindConnectionInput {
                auth_mode: Some(ProfileAuthMode::EnvKey),
                target: name.into(),
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
    }
    fs::write(&paths.config_file, "# provider removed externally\n").unwrap();
    fs::remove_file(paths.codex_home.join("missing.config.toml")).unwrap();
    fs::write(paths.codex_home.join("one.config.toml"), "model_provider='local'\n[model_providers.local]\nbase_url='https://shared.test/v1'\nwire_api='responses'\nexperimental_bearer_token='test-key-restore-not-real'\n").unwrap();
    let before = super::connection_state::fingerprints(paths).unwrap();
    let backups = service.providers.list_backups().unwrap().backups.len();
    let json = serde_json::to_value(service.list().unwrap()).unwrap();
    let refs = json["referenceStates"]
        .as_array()
        .expect("列表应包含引用核对结果");
    let find = |scope: &str, target: &str| {
        refs.iter()
            .find(|item| item["scope"] == scope && item["target"] == target)
            .unwrap()
    };
    assert_eq!(find("global", "gone")["status"], "missingTarget");
    assert_eq!(find("cli", "missing")["status"], "missingTarget");
    assert_eq!(find("cli", "one")["status"], "modified");
    assert_eq!(find("cli", "one")["actualAuthMode"], "bearerToken");
    assert!(
        find("cli", "one")["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason == "authModeChanged")
    );
    assert!(json["globalBindings"].get("gone").is_some());
    assert!(json["cliBindings"].get("missing").is_some());
    assert!(!json.to_string().contains("test-key-restore-not-real"));
    assert_eq!(
        super::connection_state::fingerprints(paths).unwrap(),
        before
    );
    assert_eq!(
        service.providers.list_backups().unwrap().backups.len(),
        backups
    );
}

#[tokio::test]
async fn reference_global_cleanup_unblocks_shared_updates_and_unreadable_cli_is_never_missing() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths();
    fs::write(&paths.config_file, "[model_providers.gone]\nname='Gone'\nbase_url='https://shared.test/v1'\nwire_api='responses'\n").unwrap();
    service
        .bind_global(BindConnectionInput {
            auth_mode: None,
            target: "gone".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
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
    fs::write(&paths.config_file, "# externally removed global target\n").unwrap();
    let list = service.list().unwrap();
    let row = list
        .reference_states
        .iter()
        .find(|row| row.scope == ConnectionReferenceScope::Global)
        .unwrap();
    let repair = service
        .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
            scope: row.scope,
            target: row.target.clone(),
            observation: row.observation.clone(),
            expected_files: list.fingerprints,
        })
        .unwrap();
    let after = service
        .clear_missing_reference(&repair.repair_token)
        .await
        .unwrap();
    assert!(!after.global_bindings.contains_key("gone"));
    assert!(after.cli_bindings.contains_key("one"));
    assert_eq!(
        fs::read_to_string(&paths.config_file).unwrap(),
        "# externally removed global target\n"
    );
    service
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![ProviderApiKeyDraft {
                id: Some(profile.api_keys[0].id.clone()),
                name: "main".into(),
                api_key: "test-key-after-cleanup-not-real".into(),
            }],
            expected_files: after.fingerprints,
        })
        .await
        .unwrap();
    assert!(
        fs::read_to_string(paths.codex_home.join("one.config.toml"))
            .unwrap()
            .contains("test-key-after-cleanup-not-real")
    );
    fs::remove_file(paths.codex_home.join("one.config.toml")).unwrap();
    fs::create_dir(paths.codex_home.join("one.config.toml")).unwrap();
    let list = service.list().unwrap();
    let row = list
        .reference_states
        .iter()
        .find(|row| row.scope == ConnectionReferenceScope::Cli)
        .unwrap();
    assert_eq!(row.status, ConnectionReferenceStatus::Unavailable);
    assert!(
        service
            .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
                scope: row.scope,
                target: row.target.clone(),
                observation: row.observation.clone(),
                expected_files: list.fingerprints
            })
            .is_err()
    );
}

#[tokio::test]
async fn reference_clear_removes_only_confirmed_missing_binding_and_restores_backup() {
    let (_root, service, environment, profile) = restore_fixture().await;
    service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::EnvKey),
            target: "one".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let paths = service.providers.paths();
    fs::remove_file(paths.codex_home.join("one.config.toml")).unwrap();
    let before = service.list().unwrap();
    let original_preferences = fs::read(&paths.provider_preferences_file).unwrap();
    let original_secrets = fs::read(&paths.providers_file).unwrap();
    let original_environment = environment.values.lock().unwrap().clone();
    let prepare = || PrepareConnectionReferenceRepairInput {
        scope: ConnectionReferenceScope::Cli,
        target: "one".into(),
        observation: "missing".into(),
        expected_files: service.list().unwrap().fingerprints,
    };
    let repair = service.prepare_reference_repair(prepare()).unwrap();
    assert!(repair.can_clear);
    // commands may recreate the ConnectionService; the edit lease must survive that boundary.
    let mut other = service.providers.connection_service();
    other.environment = environment.clone();
    let after = other
        .clear_missing_reference(&repair.repair_token)
        .await
        .unwrap();
    assert!(!after.cli_bindings.contains_key("one"));
    assert!(after.profiles.iter().any(|item| item.id == profile.id));
    assert_eq!(fs::read(&paths.providers_file).unwrap(), original_secrets);
    assert!(*environment.values.lock().unwrap() == original_environment);
    assert_eq!(after.fingerprints.config, before.fingerprints.config);
    assert_eq!(after.fingerprints.auth, before.fingerprints.auth);
    assert!(!paths.codex_home.join("one.config.toml").exists());
    assert!(
        other
            .clear_missing_reference(&repair.repair_token)
            .await
            .is_err()
    );
    let backup = service
        .providers
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|backup| {
            fs::read(
                paths
                    .backups_dir
                    .join(&backup.directory_name)
                    .join("provider-preferences.json"),
            )
            .ok()
            .as_deref()
                == Some(original_preferences.as_slice())
        })
        .unwrap();
    service.restore(&backup.directory_name).await.unwrap();
    assert_eq!(
        fs::read(&paths.provider_preferences_file).unwrap(),
        original_preferences
    );
    assert!(service.list().unwrap().cli_bindings.contains_key("one"));
    let repair = service.prepare_reference_repair(prepare()).unwrap();
    fs::write(
        paths.codex_home.join("one.config.toml"),
        "# recreated externally\n",
    )
    .unwrap();
    let current = super::connection_state::fingerprints(paths).unwrap();
    assert_eq!(
        service
            .clear_missing_reference(&repair.repair_token)
            .await
            .unwrap_err()
            .code(),
        "EXTERNAL_MODIFICATION_CONFLICT"
    );
    assert_eq!(
        super::connection_state::fingerprints(paths).unwrap(),
        current
    );
    assert_eq!(
        fs::read_to_string(paths.codex_home.join("one.config.toml")).unwrap(),
        "# recreated externally\n"
    );
}

#[tokio::test]
async fn reference_rebind_requires_explicit_lease_and_repairs_cli_auth_without_touching_other_targets()
 {
    let (_root, service, environment, profile) = restore_fixture().await;
    let paths = service.providers.paths();
    for name in ["one", "two"] {
        fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            "# keep comment\napproval_policy='on-request'\n",
        )
        .unwrap();
        service
            .bind_cli(BindConnectionInput {
                auth_mode: Some(ProfileAuthMode::EnvKey),
                target: name.into(),
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
                expected_files: service.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
    }
    let original_variable = service.list().unwrap().cli_bindings["one"]
        .variable
        .clone()
        .unwrap();
    fs::write(paths.codex_home.join("one.config.toml"), "# keep external comment\napproval_policy='never'\nmodel_provider='external'\n[model_providers.external]\nbase_url='https://changed.test/v1'\nwire_api='responses'\nexperimental_bearer_token='test-key-external-not-real'\ncustom_field='keep'\n").unwrap();
    let other = fs::read(paths.codex_home.join("two.config.toml")).unwrap();
    let original_env = environment.values.lock().unwrap().clone();
    let ordinary = service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::BearerToken),
            target: "one".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap_err();
    assert_eq!(ordinary.code(), "EXTERNAL_MODIFICATION_CONFLICT");
    let before = service.list().unwrap();
    let reference = before
        .reference_states
        .iter()
        .find(|row| row.scope == ConnectionReferenceScope::Cli && row.target == "one")
        .unwrap();
    let prepared = service
        .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
            scope: reference.scope,
            target: reference.target.clone(),
            observation: reference.observation.clone(),
            expected_files: before.fingerprints.clone(),
        })
        .unwrap();
    assert!(prepared.can_rebind);
    let after = service
        .rebind_reference(RebindConnectionReferenceInput {
            repair_token: prepared.repair_token,
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: Some(ProfileAuthMode::BearerToken),
        })
        .await
        .unwrap();
    assert_eq!(
        after.cli_bindings["one"].auth_mode,
        Some(ProfileAuthMode::BearerToken)
    );
    assert!(after.cli_bindings["one"].variable.is_none());
    assert_eq!(
        after
            .reference_states
            .iter()
            .find(|row| row.target == "one")
            .unwrap()
            .status,
        ConnectionReferenceStatus::Matched
    );
    let updated = fs::read_to_string(paths.codex_home.join("one.config.toml")).unwrap();
    assert!(updated.contains("# keep external comment"));
    assert!(updated.contains("custom_field='keep'") || updated.contains("custom_field = 'keep'"));
    assert!(updated.contains("test-key-restore-not-real"));
    assert_eq!(
        fs::read(paths.codex_home.join("two.config.toml")).unwrap(),
        other
    );
    assert!(*environment.values.lock().unwrap() == original_env);
    assert!(
        environment
            .values
            .lock()
            .unwrap()
            .contains_key(&original_variable)
    );
    assert_eq!(after.fingerprints.config, before.fingerprints.config);
    assert_eq!(after.fingerprints.auth, before.fingerprints.auth);
    service
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![ProviderApiKeyDraft {
                id: Some(profile.api_keys[0].id.clone()),
                name: "main".into(),
                api_key: "test-key-repaired-not-real".into(),
            }],
            expected_files: after.fingerprints,
        })
        .await
        .unwrap();
    assert!(
        fs::read_to_string(paths.codex_home.join("one.config.toml"))
            .unwrap()
            .contains("test-key-repaired-not-real")
    );
}

#[tokio::test]
async fn reference_repair_rechecks_environment_and_global_target_and_rolls_back_failed_auth() {
    use super::transaction_service::{FileOps, ManagedFileKind, StdFileOps, WritePhase};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    struct FailAuth(AtomicBool);
    impl FileOps for FailAuth {
        fn read_optional(&self, path: &Path) -> Result<Option<Vec<u8>>, crate::error::AppError> {
            StdFileOps.read_optional(path)
        }
        fn write(
            &self,
            path: &Path,
            bytes: &[u8],
            kind: ManagedFileKind,
            phase: WritePhase,
        ) -> Result<(), crate::error::AppError> {
            if kind == ManagedFileKind::Auth
                && phase == WritePhase::Forward
                && self.0.load(Ordering::SeqCst)
            {
                return Err(crate::error::AppError::new(
                    "INJECTED_WRITE_FAILURE",
                    "测试写入失败。",
                    "test failure",
                ));
            }
            StdFileOps.write(path, bytes, kind, phase)
        }
        fn remove_if_exists(
            &self,
            path: &Path,
            kind: ManagedFileKind,
            phase: WritePhase,
        ) -> Result<(), crate::error::AppError> {
            StdFileOps.remove_if_exists(path, kind, phase)
        }
    }
    let (_root, mut service, environment, profile) = restore_fixture().await;
    let paths = service.providers.paths().clone();
    let failure = Arc::new(FailAuth(AtomicBool::new(false)));
    service.providers = ProviderService::with_file_ops(paths.clone(), "test", failure.clone());
    fs::write(&paths.config_file, "model_provider='global'\n[model_providers.global]\nname='Global'\nbase_url='https://shared.test/v1'\nwire_api='responses'\nunknown='preserve'\n").unwrap();
    service
        .bind_global(BindConnectionInput {
            auth_mode: None,
            target: "global".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: service.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let external = fs::read_to_string(&paths.config_file)
        .unwrap()
        .replace("https://shared.test/v1", "https://external.test/v1");
    fs::write(&paths.config_file, &external).unwrap();
    fs::write(
        &paths.auth_file,
        super::auth_service::render_auth_json("test-key-current-external-not-real").unwrap(),
    )
    .unwrap();
    let prepare = |scope, target: &str| {
        let list = service.list().unwrap();
        let row = list
            .reference_states
            .iter()
            .find(|row| row.scope == scope && row.target == target)
            .unwrap();
        service
            .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
                scope,
                target: target.into(),
                observation: row.observation.clone(),
                expected_files: list.fingerprints,
            })
            .unwrap()
    };
    let repaired = prepare(ConnectionReferenceScope::Global, "global");
    let before = super::connection_state::fingerprints(&paths).unwrap();
    failure.0.store(true, Ordering::SeqCst);
    let error = service
        .rebind_reference(RebindConnectionReferenceInput {
            repair_token: repaired.repair_token,
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: None,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code(), "TRANSACTION_FAILED_ROLLED_BACK");
    assert_eq!(fs::read_to_string(&paths.config_file).unwrap(), external);
    assert_eq!(
        super::connection_state::fingerprints(&paths)
            .unwrap()
            .auth
            .sha256,
        before.auth.sha256
    );
    failure.0.store(false, Ordering::SeqCst);
    let repaired = prepare(ConnectionReferenceScope::Global, "global");
    let list = service
        .rebind_reference(RebindConnectionReferenceInput {
            repair_token: repaired.repair_token,
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: None,
        })
        .await
        .unwrap();
    assert_eq!(
        list.reference_states[0].status,
        ConnectionReferenceStatus::Matched
    );
    assert!(
        fs::read_to_string(&paths.config_file)
            .unwrap()
            .contains("unknown='preserve'")
    );
    service
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::EnvKey),
            target: "one".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: list.fingerprints,
        })
        .await
        .unwrap();
    let variable = service.list().unwrap().cli_bindings["one"]
        .variable
        .clone()
        .unwrap();
    environment.values.lock().unwrap().insert(
        variable.clone(),
        UserValue::text("test-key-first-drift-not-real"),
    );
    let repaired = prepare(ConnectionReferenceScope::Cli, "one");
    environment.values.lock().unwrap().insert(
        variable.clone(),
        UserValue::text("test-key-second-drift-not-real"),
    );
    assert_eq!(
        service
            .rebind_reference(RebindConnectionReferenceInput {
                repair_token: repaired.repair_token,
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                api_key_id: profile.api_keys[0].id.clone(),
                auth_mode: Some(ProfileAuthMode::BearerToken)
            })
            .await
            .unwrap_err()
            .code(),
        "EXTERNAL_MODIFICATION_CONFLICT"
    );
    let repaired = prepare(ConnectionReferenceScope::Cli, "one");
    let list = service
        .rebind_reference(RebindConnectionReferenceInput {
            repair_token: repaired.repair_token,
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: Some(ProfileAuthMode::EnvKey),
        })
        .await
        .unwrap();
    assert_ne!(
        list.cli_bindings["one"].variable.as_deref(),
        Some(variable.as_str())
    );
    assert!(
        environment.values.lock().unwrap()[&variable]
            == UserValue::text("test-key-second-drift-not-real")
    );
    assert_eq!(
        list.reference_states
            .iter()
            .find(|row| row.target == "one")
            .unwrap()
            .status,
        ConnectionReferenceStatus::Matched
    );
}

#[tokio::test]
async fn reference_repair_isolates_an_externally_inherited_cli_route() {
    let (_root, service, _environment, profile) = restore_fixture().await;
    let paths = service.providers.paths();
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
    let global = "model_provider='inherited'\n[model_providers.inherited]\nname='Inherited'\nbase_url='https://external.test/v1'\nwire_api='responses'\nexperimental_bearer_token='test-key-inherited-not-real'\nextra='keep'\n";
    fs::write(&paths.config_file, global).unwrap();
    fs::write(
        paths.codex_home.join("one.config.toml"),
        "# now inherits entire route\nmodel='custom-model'\n",
    )
    .unwrap();
    let list = service.list().unwrap();
    let row = list
        .reference_states
        .iter()
        .find(|row| row.target == "one")
        .unwrap();
    let repair = service
        .prepare_reference_repair(PrepareConnectionReferenceRepairInput {
            scope: row.scope,
            target: row.target.clone(),
            observation: row.observation.clone(),
            expected_files: list.fingerprints,
        })
        .unwrap();
    let result = service
        .rebind_reference(RebindConnectionReferenceInput {
            repair_token: repair.repair_token,
            connection_id: profile.id,
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: Some(ProfileAuthMode::BearerToken),
        })
        .await
        .unwrap();
    assert_eq!(
        result
            .reference_states
            .iter()
            .find(|row| row.target == "one")
            .unwrap()
            .status,
        ConnectionReferenceStatus::Matched
    );
    assert_eq!(fs::read_to_string(&paths.config_file).unwrap(), global);
    let local = fs::read_to_string(paths.codex_home.join("one.config.toml")).unwrap();
    assert!(local.contains("# now inherits entire route"));
    assert!(local.contains("test-key-restore-not-real"));
    let document = super::config_service::parse_document(&local).unwrap();
    let route = document["model_provider"].as_str().unwrap();
    assert_eq!(
        document["model_providers"][route]["extra"].as_str(),
        Some("keep")
    );
}
