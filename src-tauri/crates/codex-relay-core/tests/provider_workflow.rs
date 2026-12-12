use codex_relay_core::infrastructure::path_service::AppPaths;
use codex_relay_core::models::cli_profile::ProfileAuthMode;
use codex_relay_core::models::connection::{
    BindConnectionInput, CreateCliProfileEntry, CreateCliProfilesInput, CreateConnectionInput,
};
use codex_relay_core::models::provider::{
    CreateProviderInput, UpdateProviderInput, UpdateProviderPreferenceInput,
};
use codex_relay_core::services::provider_service::ProviderService;
use serde_json::Value;
use std::fs;

const INITIAL_CONFIG: &str = r#"# preserve this user comment
model = "original-model"
model_provider = "provider-a"

[features]
web_search = true

[model_providers.provider-a]
name = "Provider A"
base_url = "https://provider-a.example.test/v1"
wire_api = "responses"
custom_option = "keep-me"
"#;

const INITIAL_AUTH: &str = "{\n  \"OPENAI_API_KEY\": \"test-key-a-not-real\"\n}\n";
const INITIAL_PROVIDERS: &str = r#"{
  "version": 1,
  "providers": {
    "provider-a": {
      "apiKey": "test-key-a-not-real"
    }
  }
}
"#;
const INITIAL_PREFERENCES: &str = r#"{
  "version": 1,
  "providers": {
    "provider-a": {
      "models": [
        "gpt-5.6-sol"
      ],
      "selectedModel": "gpt-5.6-sol",
      "reasoningEfforts": {
        "gpt-5.6-sol": "medium"
      }
    }
  }
}
"#;

fn setup() -> (tempfile::TempDir, AppPaths, ProviderService) {
    let directory = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(
        directory.path().join("codex"),
        directory.path().join("app-data"),
    )
    .unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::create_dir_all(&paths.app_data_dir).unwrap();
    fs::write(&paths.config_file, INITIAL_CONFIG).unwrap();
    fs::write(&paths.auth_file, INITIAL_AUTH).unwrap();
    fs::write(&paths.providers_file, INITIAL_PROVIDERS).unwrap();
    fs::write(&paths.provider_preferences_file, INITIAL_PREFERENCES).unwrap();
    let service = ProviderService::new(paths.clone(), "0.1.0");
    (directory, paths, service)
}

async fn setup_self_bound_provider() -> (tempfile::TempDir, AppPaths, ProviderService) {
    let (directory, paths, service) = setup();
    service
        .create_provider(CreateProviderInput {
            id: "provider-b".into(),
            name: "Provider B".into(),
            base_url_name: "主地址".into(),
            base_url: "https://provider-b.example.test/v1".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-5.6-sol".into()],
            fast_enabled: false,
            api_key_name: "主密钥".into(),
            api_key: "test-key-b-not-real".into(),
            activate_after_save: false,
            expected_files: service.list_providers().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let connections = service.connection_service();
    let catalog = connections.list().unwrap();
    let binding = &catalog.global_bindings["provider-b"];
    connections
        .bind_global(BindConnectionInput {
            target: "provider-b".into(),
            connection_id: binding.connection_id.clone(),
            base_url_id: binding.base_url_id.clone(),
            api_key_id: binding.api_key_id.clone(),
            auth_mode: None,
            expected_files: catalog.fingerprints,
        })
        .await
        .unwrap();
    (directory, paths, service)
}

#[tokio::test]
async fn deleting_provider_with_only_its_own_connection_binding_is_backed_up_and_restorable() {
    let (_directory, paths, service) = setup_self_bound_provider().await;
    let connections = service.connection_service();
    let before = [
        fs::read(&paths.config_file).unwrap(),
        fs::read(&paths.auth_file).unwrap(),
        fs::read(&paths.providers_file).unwrap(),
        fs::read(&paths.provider_preferences_file).unwrap(),
    ];
    let backups = service.list_backups().unwrap().backups;

    let outcome = service
        .delete_provider("provider-b", service.list_providers().unwrap().fingerprints)
        .await
        .expect("the Provider's own binding must not count as another entry");

    assert_eq!(outcome.providers.len(), 1);
    assert!(outcome.providers[0].is_active);
    assert_eq!(outcome.providers[0].id, "provider-a");
    assert_eq!(fs::read(&paths.auth_file).unwrap(), before[1]);
    let catalog = connections.list().unwrap();
    assert!(!catalog.global_bindings.contains_key("provider-b"));
    assert!(
        !catalog
            .profiles
            .iter()
            .any(|profile| profile.id == "provider-b")
    );
    let config = fs::read_to_string(&paths.config_file).unwrap();
    assert!(config.contains("# preserve this user comment"));
    assert!(config.contains("custom_option = \"keep-me\""));
    let secrets: Value = serde_json::from_slice(&fs::read(&paths.providers_file).unwrap()).unwrap();
    assert!(secrets["connectionKeys"].get("provider-b").is_none());

    let backup = service
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|item| {
            !backups
                .iter()
                .any(|old| old.directory_name == item.directory_name)
        })
        .unwrap();
    service
        .restore_backup(&backup.directory_name)
        .await
        .unwrap();
    assert_eq!(fs::read(&paths.config_file).unwrap(), before[0]);
    assert_eq!(fs::read(&paths.auth_file).unwrap(), before[1]);
    assert_eq!(fs::read(&paths.providers_file).unwrap(), before[2]);
    assert_eq!(
        fs::read(&paths.provider_preferences_file).unwrap(),
        before[3]
    );
}

#[tokio::test]
async fn deleting_provider_still_protects_other_global_and_cli_connection_references() {
    for cli_reference in [false, true] {
        let (_directory, paths, service) = setup_self_bound_provider().await;
        let connections = service.connection_service();
        let catalog = connections.list().unwrap();
        let binding = &catalog.global_bindings["provider-b"];
        let profile_path = paths.codex_home.join("shared-cli.config.toml");
        let profile_before = if cli_reference {
            connections
                .create_cli_profiles(CreateCliProfilesInput {
                    connection_id: binding.connection_id.clone(),
                    base_url_id: binding.base_url_id.clone(),
                    entries: vec![CreateCliProfileEntry {
                        profile_name: "shared-cli".into(),
                        api_key_id: binding.api_key_id.clone(),
                        auth_mode: Some(ProfileAuthMode::BearerToken),
                        model: None,
                        overwrite_existing: false,
                    }],
                    expected_files: catalog.fingerprints,
                })
                .await
                .unwrap();
            Some(fs::read(&profile_path).unwrap())
        } else {
            connections
                .bind_global(BindConnectionInput {
                    target: "provider-a".into(),
                    connection_id: binding.connection_id.clone(),
                    base_url_id: binding.base_url_id.clone(),
                    api_key_id: binding.api_key_id.clone(),
                    auth_mode: None,
                    expected_files: catalog.fingerprints,
                })
                .await
                .unwrap();
            None
        };
        let before = service.list_providers().unwrap().fingerprints;
        let backups = service.list_backups().unwrap().backups.len();

        let error = service
            .delete_provider("provider-b", before.clone())
            .await
            .unwrap_err();

        assert_eq!(error.code(), "CONNECTION_ENTRY_IN_USE");
        assert_eq!(service.list_providers().unwrap().fingerprints, before);
        assert_eq!(service.list_backups().unwrap().backups.len(), backups);
        if let Some(bytes) = profile_before {
            assert_eq!(fs::read(profile_path).unwrap(), bytes);
        }
    }
}

#[tokio::test]
async fn deleting_provider_bound_to_an_independent_connection_preserves_the_connection() {
    let (_directory, paths, service) = setup_self_bound_provider().await;
    let connections = service.connection_service();
    let catalog = connections
        .create(CreateConnectionInput {
            name: "独立连接".into(),
            base_url_name: "主地址".into(),
            base_url: "https://independent.example.test/v1".into(),
            api_key_name: "主密钥".into(),
            api_key: "test-key-independent-not-real".into(),
            expected_files: connections.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let profile = catalog
        .profiles
        .iter()
        .find(|item| item.name == "独立连接")
        .unwrap();
    connections
        .bind_global(BindConnectionInput {
            target: "provider-b".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            auth_mode: None,
            expected_files: catalog.fingerprints,
        })
        .await
        .unwrap();
    let auth_before = fs::read(&paths.auth_file).unwrap();
    let before = service.list_providers().unwrap().fingerprints;
    let active_error = service
        .delete_provider("provider-a", before.clone())
        .await
        .unwrap_err();
    assert_eq!(active_error.code(), "ACTIVE_PROVIDER_DELETE_FORBIDDEN");
    assert_eq!(service.list_providers().unwrap().fingerprints, before);

    service.delete_provider("provider-b", before).await.unwrap();

    let after = connections.list().unwrap();
    assert!(after.profiles.iter().any(|item| item.id == profile.id));
    assert!(!after.global_bindings.contains_key("provider-b"));
    let secrets: Value = serde_json::from_slice(&fs::read(&paths.providers_file).unwrap()).unwrap();
    assert!(secrets["connectionKeys"].get(&profile.id).is_some());
    assert_eq!(fs::read(&paths.auth_file).unwrap(), auth_before);
}

#[tokio::test]
async fn editing_provider_to_gpt_6_astra_saves_and_applies_model_preferences() {
    let (_directory, paths, service) = setup();
    let state = service.list_providers().unwrap();
    let astra = state
        .model_catalog
        .iter()
        .find(|model| model.id == "gpt-6-astra")
        .expect("the editor catalog should offer gpt-6-astra");
    assert_eq!(astra.default_reasoning_effort, "low");
    assert_eq!(
        astra.reasoning_efforts,
        ["low", "medium", "high", "xhigh", "max"]
    );
    assert!(astra.supports_fast);

    service
        .update_provider(UpdateProviderInput {
            id: "provider-a".into(),
            name: "Provider A".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-6-astra".into()],
            fast_enabled: true,
            sync_if_active: true,
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();

    let state = service.list_providers().unwrap();
    let provider = &state.providers[0];
    assert_eq!(provider.models, ["gpt-6-astra"]);
    assert_eq!(provider.selected_model.as_deref(), Some("gpt-6-astra"));
    assert_eq!(provider.reasoning_efforts["gpt-6-astra"], "low");
    assert!(provider.fast_enabled);
    let config = fs::read_to_string(&paths.config_file).unwrap();
    let document = config.parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(document["model"].as_str(), Some("gpt-6-astra"));
    assert_eq!(document["model_reasoning_effort"].as_str(), Some("low"));
    assert_eq!(document["service_tier"].as_str(), Some("fast"));

    for effort in ["low", "medium", "high", "xhigh", "max"] {
        service
            .update_provider_preference(UpdateProviderPreferenceInput {
                provider_id: "provider-a".into(),
                model: "gpt-6-astra".into(),
                reasoning_effort: effort.into(),
                expected_files: service.list_providers().unwrap().fingerprints,
            })
            .await
            .unwrap();

        let state = service.list_providers().unwrap();
        assert_eq!(state.providers[0].reasoning_efforts["gpt-6-astra"], effort);
        let config = fs::read_to_string(&paths.config_file).unwrap();
        let document = config.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(document["model_reasoning_effort"].as_str(), Some(effort));
    }

    let state = service.list_providers().unwrap();
    assert_eq!(state.providers[0].reasoning_efforts["gpt-6-astra"], "max");
    let config = fs::read_to_string(&paths.config_file).unwrap();
    let document = config.parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(document["model_reasoning_effort"].as_str(), Some("max"));
    assert_eq!(document["model_provider"].as_str(), Some("provider-a"));
    assert_eq!(document["features"]["web_search"].as_bool(), Some(true));
    assert_eq!(
        document["model_providers"]["provider-a"]["custom_option"].as_str(),
        Some("keep-me")
    );
    assert!(config.contains("# preserve this user comment"));
    assert_eq!(fs::read_to_string(&paths.auth_file).unwrap(), INITIAL_AUTH);

    let managed_paths = [
        &paths.config_file,
        &paths.auth_file,
        &paths.providers_file,
        &paths.provider_preferences_file,
    ];
    let original_files = managed_paths.map(|path| fs::read(path).unwrap());
    for effort in ["ultra", "none"] {
        let error = service
            .update_provider_preference(UpdateProviderPreferenceInput {
                provider_id: "provider-a".into(),
                model: "gpt-6-astra".into(),
                reasoning_effort: effort.into(),
                expected_files: service.list_providers().unwrap().fingerprints,
            })
            .await
            .unwrap_err();

        assert_eq!(error.code(), "INVALID_MODEL_REASONING_EFFORT");
        assert_eq!(
            managed_paths.map(|path| fs::read(path).unwrap()),
            original_files
        );
    }
}

#[tokio::test]
async fn legacy_gpt_6_astra_ultra_is_read_only_until_a_transaction_saves_max() {
    let (_directory, paths, service) = setup();
    service
        .update_provider(UpdateProviderInput {
            id: "provider-a".into(),
            name: "Provider A".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-6-astra".into()],
            fast_enabled: true,
            sync_if_active: true,
            expected_files: service.list_providers().unwrap().fingerprints,
        })
        .await
        .unwrap();

    let mut preferences: Value =
        serde_json::from_slice(&fs::read(&paths.provider_preferences_file).unwrap()).unwrap();
    preferences["providers"]["provider-a"]["modelPreference"]["reasoningEfforts"]["gpt-6-astra"] =
        "ultra".into();
    fs::write(
        &paths.provider_preferences_file,
        serde_json::to_string_pretty(&preferences).unwrap() + "\n",
    )
    .unwrap();
    let mut document = fs::read_to_string(&paths.config_file)
        .unwrap()
        .parse::<toml_edit::DocumentMut>()
        .unwrap();
    document["model_reasoning_effort"] = toml_edit::value("ultra");
    fs::write(&paths.config_file, document.to_string()).unwrap();

    let managed_paths = [
        &paths.config_file,
        &paths.auth_file,
        &paths.providers_file,
        &paths.provider_preferences_file,
    ];
    let original_files = managed_paths.map(|path| fs::read(path).unwrap());
    let backup_count = service.list_backups().unwrap().backups.len();

    let state = service.list_providers().unwrap();
    assert_eq!(state.providers[0].reasoning_efforts["gpt-6-astra"], "max");
    assert!(state.providers[0].fast_enabled);
    assert_eq!(
        managed_paths.map(|path| fs::read(path).unwrap()),
        original_files
    );
    assert_eq!(service.list_backups().unwrap().backups.len(), backup_count);

    service.switch_provider("provider-a").await.unwrap();

    let preferences: Value =
        serde_json::from_slice(&fs::read(&paths.provider_preferences_file).unwrap()).unwrap();
    assert_eq!(
        preferences["providers"]["provider-a"]["modelPreference"]["reasoningEfforts"]["gpt-6-astra"],
        "max"
    );
    let config = fs::read_to_string(&paths.config_file).unwrap();
    let document = config.parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(document["model_reasoning_effort"].as_str(), Some("max"));
    assert_eq!(document["model"].as_str(), Some("gpt-6-astra"));
    assert_eq!(document["service_tier"].as_str(), Some("fast"));
    assert_eq!(fs::read(&paths.auth_file).unwrap(), original_files[1]);
    assert_eq!(fs::read(&paths.providers_file).unwrap(), original_files[2]);

    let snapshot = service
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|backup| backup.metadata.operation == "switch_provider")
        .unwrap();
    service
        .restore_backup(&snapshot.directory_name)
        .await
        .unwrap();
    assert_eq!(
        managed_paths.map(|path| fs::read(path).unwrap()),
        original_files
    );
    assert_eq!(
        service.list_providers().unwrap().providers[0].reasoning_efforts["gpt-6-astra"],
        "max"
    );
}

#[tokio::test]
async fn editing_provider_to_gpt_6_1_sol_saves_and_applies_model_preferences() {
    assert_gpt_6_ultra_model_preferences("gpt-6.1-sol").await;
}

#[tokio::test]
async fn editing_provider_to_gpt_6_2_astra_saves_and_applies_model_preferences() {
    assert_gpt_6_ultra_model_preferences("gpt-6.2-astra").await;
}

#[tokio::test]
async fn editing_provider_to_gpt_6_2_sol_saves_and_applies_model_preferences() {
    assert_gpt_6_ultra_model_preferences("gpt-6.2-sol").await;
}

#[tokio::test]
async fn editing_provider_to_gpt_6_3_astra_saves_and_applies_model_preferences() {
    let (_directory, paths, service) = setup();
    let state = service.list_providers().unwrap();
    let model = state
        .model_catalog
        .iter()
        .find(|model| model.id == "gpt-6.3-astra")
        .expect("the editor catalog should offer gpt-6.3-astra");
    assert_eq!(
        model.reasoning_efforts,
        ["low", "medium", "high", "xhigh", "max"]
    );
    assert_eq!(model.default_reasoning_effort, "low");
    assert!(model.supports_fast);

    service
        .update_provider(UpdateProviderInput {
            id: "provider-a".into(),
            name: "Provider A".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-6.3-astra".into()],
            fast_enabled: true,
            sync_if_active: true,
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();

    let mut state = service.list_providers().unwrap();
    assert_eq!(
        state.providers[0].selected_model.as_deref(),
        Some("gpt-6.3-astra")
    );
    assert_eq!(state.providers[0].reasoning_efforts["gpt-6.3-astra"], "low");
    assert!(state.providers[0].fast_enabled);

    for effort in ["low", "medium", "high", "xhigh", "max"] {
        service
            .update_provider_preference(UpdateProviderPreferenceInput {
                provider_id: "provider-a".into(),
                model: "gpt-6.3-astra".into(),
                reasoning_effort: effort.into(),
                expected_files: state.fingerprints,
            })
            .await
            .unwrap();

        state = service.list_providers().unwrap();
        assert_eq!(
            state.providers[0].reasoning_efforts["gpt-6.3-astra"],
            effort
        );
        assert!(state.providers[0].fast_enabled);
        let config = fs::read_to_string(&paths.config_file).unwrap();
        let document = config.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(document["model"].as_str(), Some("gpt-6.3-astra"));
        assert_eq!(document["model_reasoning_effort"].as_str(), Some(effort));
        assert_eq!(document["service_tier"].as_str(), Some("fast"));
    }

    let managed_paths = [
        &paths.config_file,
        &paths.auth_file,
        &paths.providers_file,
        &paths.provider_preferences_file,
    ];
    let original_files = managed_paths.map(|path| fs::read(path).unwrap());
    for effort in ["ultra", "none"] {
        let error = service
            .update_provider_preference(UpdateProviderPreferenceInput {
                provider_id: "provider-a".into(),
                model: "gpt-6.3-astra".into(),
                reasoning_effort: effort.into(),
                expected_files: service.list_providers().unwrap().fingerprints,
            })
            .await
            .unwrap_err();

        assert_eq!(error.code(), "INVALID_MODEL_REASONING_EFFORT");
        assert_eq!(
            managed_paths.map(|path| fs::read(path).unwrap()),
            original_files
        );
    }
}

async fn assert_gpt_6_ultra_model_preferences(model_id: &str) {
    let (_directory, paths, service) = setup();
    let state = service.list_providers().unwrap();
    let model = state
        .model_catalog
        .iter()
        .find(|model| model.id == model_id)
        .unwrap_or_else(|| panic!("the editor catalog should offer {model_id}"));
    assert_eq!(
        model.reasoning_efforts,
        ["low", "medium", "high", "xhigh", "max", "ultra"]
    );
    assert_eq!(model.default_reasoning_effort, "low");
    assert!(model.supports_fast);

    service
        .update_provider(UpdateProviderInput {
            id: "provider-a".into(),
            name: "Provider A".into(),
            wire_api: "responses".into(),
            models: vec![model_id.into()],
            fast_enabled: true,
            sync_if_active: true,
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();

    let state = service.list_providers().unwrap();
    let provider = &state.providers[0];
    assert_eq!(provider.models, [model_id]);
    assert_eq!(provider.selected_model.as_deref(), Some(model_id));
    assert_eq!(provider.reasoning_efforts[model_id], "low");
    assert!(provider.fast_enabled);
    let config = fs::read_to_string(&paths.config_file).unwrap();
    let document = config.parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(document["model"].as_str(), Some(model_id));
    assert_eq!(document["model_reasoning_effort"].as_str(), Some("low"));
    assert_eq!(document["service_tier"].as_str(), Some("fast"));

    for effort in ["low", "medium", "high", "xhigh", "max", "ultra"] {
        service
            .update_provider_preference(UpdateProviderPreferenceInput {
                provider_id: "provider-a".into(),
                model: model_id.into(),
                reasoning_effort: effort.into(),
                expected_files: service.list_providers().unwrap().fingerprints,
            })
            .await
            .unwrap();

        let state = service.list_providers().unwrap();
        assert_eq!(state.providers[0].reasoning_efforts[model_id], effort);
        assert!(state.providers[0].fast_enabled);
        let config = fs::read_to_string(&paths.config_file).unwrap();
        let document = config.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(document["model_reasoning_effort"].as_str(), Some(effort));
        assert_eq!(document["service_tier"].as_str(), Some("fast"));
        assert_eq!(document["model_provider"].as_str(), Some("provider-a"));
        assert_eq!(document["features"]["web_search"].as_bool(), Some(true));
        assert!(config.contains("# preserve this user comment"));
    }
    assert_eq!(fs::read_to_string(&paths.auth_file).unwrap(), INITIAL_AUTH);

    let managed_paths = [
        &paths.config_file,
        &paths.auth_file,
        &paths.providers_file,
        &paths.provider_preferences_file,
    ];
    let original_files = managed_paths.map(|path| fs::read(path).unwrap());
    let error = service
        .update_provider_preference(UpdateProviderPreferenceInput {
            provider_id: "provider-a".into(),
            model: model_id.into(),
            reasoning_effort: "none".into(),
            expected_files: service.list_providers().unwrap().fingerprints,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_MODEL_REASONING_EFFORT");
    assert_eq!(
        managed_paths.map(|path| fs::read(path).unwrap()),
        original_files
    );
}

#[tokio::test]
async fn provider_workflow_preserves_unknown_config_and_restores_original_bytes() {
    let (_directory, paths, service) = setup();
    let original_config = fs::read(&paths.config_file).unwrap();
    let original_auth = fs::read(&paths.auth_file).unwrap();
    let original_providers = fs::read(&paths.providers_file).unwrap();
    let original_preferences = fs::read(&paths.provider_preferences_file).unwrap();

    let state = service.list_providers().unwrap();
    service
        .create_provider(CreateProviderInput {
            id: "provider-b".into(),
            name: "Provider B".into(),
            base_url_name: "主用地址".into(),
            base_url: "https://provider-b.example.test/v1".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-5.6-sol".into(), "gpt-5.4-mini".into()],
            fast_enabled: false,
            api_key_name: "主用密钥".into(),
            api_key: "test-key-b-not-real".into(),
            activate_after_save: false,
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();

    let state = service.list_providers().unwrap();
    service
        .update_provider(UpdateProviderInput {
            id: "provider-b".into(),
            name: "Provider B Updated".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-5.4-mini".into()],
            fast_enabled: false,
            sync_if_active: false,
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();

    let config_after_update = fs::read_to_string(&paths.config_file).unwrap();
    assert!(config_after_update.contains("# preserve this user comment"));
    assert!(config_after_update.contains("[features]"));
    assert!(config_after_update.contains("web_search = true"));
    assert!(config_after_update.contains("custom_option = \"keep-me\""));

    service.switch_provider("provider-b").await.unwrap();
    let auth: Value = serde_json::from_slice(&fs::read(&paths.auth_file).unwrap()).unwrap();
    assert_eq!(auth["OPENAI_API_KEY"], "test-key-b-not-real");

    let active_delete = service
        .delete_provider("provider-b", service.list_providers().unwrap().fingerprints)
        .await
        .unwrap_err();
    assert_eq!(active_delete.code(), "ACTIVE_PROVIDER_DELETE_FORBIDDEN");

    service.switch_provider("provider-a").await.unwrap();
    let mut preferences: Value =
        serde_json::from_slice(&fs::read(&paths.provider_preferences_file).unwrap()).unwrap();
    if preferences.get("connections").is_none() {
        preferences["connections"] = serde_json::to_value(
            codex_relay_core::models::connection::ConnectionCatalog::default(),
        )
        .unwrap();
    }
    preferences["connections"]["modelOptions"] = serde_json::json!([{
        "target": {"kind":"connectionKey","connectionId":"provider-b","baseUrlId":"legacy-default","apiKeyId":"legacy-default"},
        "manualModels": ["former-candidate"], "fetchedModels": []
    }]);
    fs::write(
        &paths.provider_preferences_file,
        serde_json::to_vec(&preferences).unwrap(),
    )
    .unwrap();
    service
        .delete_provider("provider-b", service.list_providers().unwrap().fingerprints)
        .await
        .unwrap();
    let after_delete = fs::read_to_string(&paths.provider_preferences_file).unwrap();
    assert!(!after_delete.contains("former-candidate"));

    let original_snapshot = service
        .list_backups()
        .unwrap()
        .backups
        .into_iter()
        .find(|backup| backup.metadata.operation == "create_provider")
        .expect("create backup should capture the original state");
    service
        .restore_backup(&original_snapshot.directory_name)
        .await
        .unwrap();

    assert_eq!(fs::read(&paths.config_file).unwrap(), original_config);
    assert_eq!(fs::read(&paths.auth_file).unwrap(), original_auth);
    assert_eq!(fs::read(&paths.providers_file).unwrap(), original_providers);
    assert_eq!(
        fs::read(&paths.provider_preferences_file).unwrap(),
        original_preferences
    );
}
