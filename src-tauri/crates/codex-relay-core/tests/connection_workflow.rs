use codex_relay_core::infrastructure::path_service::AppPaths;
use codex_relay_core::models::connection::BindConnectionInput;
use codex_relay_core::models::connection::CreateConnectionInput;
use codex_relay_core::services::provider_service::ProviderService;
use std::fs;

#[tokio::test]
async fn global_provider_can_bind_an_independent_connection_without_secret_copy() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::write(&paths.config_file, "# keep\nmodel_provider = \"example\"\n[model_providers.example]\nname = \"旧路由\"\nbase_url = \"https://old.test/v1\"\nwire_api = \"responses\"\nunknown = true\n").unwrap();
    let providers = ProviderService::new(paths.clone(), "test");
    let service = providers.connection_service();
    let before = service.list().unwrap();
    let created = service
        .create(CreateConnectionInput {
            name: "共享".into(),
            base_url_name: "主地址".into(),
            base_url: "https://shared.test/v1".into(),
            api_key_name: "主密钥".into(),
            api_key: "test-key-shared-not-real".into(),
            expected_files: before.fingerprints,
        })
        .await
        .unwrap();
    let shared = created
        .profiles
        .iter()
        .find(|profile| profile.name == "共享")
        .unwrap();
    service
        .bind_global(BindConnectionInput {
            auth_mode: Some(codex_relay_core::models::cli_profile::ProfileAuthMode::EnvKey),
            target: "example".into(),
            connection_id: shared.id.clone(),
            base_url_id: shared.base_urls[0].id.clone(),
            api_key_id: shared.api_keys[0].id.clone(),
            expected_files: created.fingerprints,
        })
        .await
        .unwrap();
    let state = providers.list_providers().unwrap();
    assert_eq!(state.providers[0].base_url, "https://shared.test/v1");
    assert_eq!(state.providers[0].api_keys[0].name, "主密钥");
    assert!(
        fs::read_to_string(&paths.config_file)
            .unwrap()
            .contains("unknown = true")
    );
    let secrets: serde_json::Value =
        serde_json::from_slice(&fs::read(&paths.providers_file).unwrap()).unwrap();
    assert!(secrets["providers"].get("example").is_none());
    assert_eq!(secrets["connectionKeys"].as_object().unwrap().len(), 1);
    assert!(
        fs::read_to_string(&paths.auth_file)
            .unwrap()
            .contains("test-key-shared-not-real")
    );
    providers
        .update_provider(codex_relay_core::models::provider::UpdateProviderInput {
            id: "example".into(),
            name: "已关联".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-5.6-sol".into()],
            fast_enabled: false,
            sync_if_active: true,
            expected_files: providers.list_providers().unwrap().fingerprints,
        })
        .await
        .unwrap();
    providers.switch_provider("example").await.unwrap();
}

#[tokio::test]
async fn independent_connection_is_saved_without_creating_global_provider() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let providers = ProviderService::new(paths.clone(), "test");
    let service = providers.connection_service();
    let before = service.list().unwrap();
    let result = service
        .create(CreateConnectionInput {
            name: "独立档案".into(),
            base_url_name: "主地址".into(),
            base_url: "https://connection.test/v1".into(),
            api_key_name: "主密钥".into(),
            api_key: "test-key-connection-not-real".into(),
            expected_files: before.fingerprints,
        })
        .await
        .unwrap();
    assert_eq!(result.profiles.len(), 1);
    assert_eq!(result.profiles[0].name, "独立档案");
    assert_eq!(result.profiles[0].api_keys[0].name, "主密钥");
    assert!(
        !serde_json::to_string(&result)
            .unwrap()
            .contains("test-key-connection-not-real")
    );
    assert!(providers.list_providers().unwrap().providers.is_empty());
    assert!(!paths.config_file.exists());
    assert!(!paths.auth_file.exists());
    assert_eq!(
        service.list().unwrap().profiles[0].id,
        result.profiles[0].id
    );
}

#[test]
fn legacy_connection_catalog_is_read_only_and_secret_free() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::write(&paths.config_file, "model_provider = \"example\"\n[model_providers.example]\nname = \"示例\"\nbase_url = \"https://example.test/v1\"\nwire_api = \"responses\"\n").unwrap();
    let original = fs::read(&paths.config_file).unwrap();
    let service = ProviderService::new(paths.clone(), "test");
    let catalog = service.connection_service().list().unwrap();
    assert_eq!(catalog.profiles.len(), 1);
    assert_eq!(catalog.profiles[0].name, "示例");
    assert_eq!(
        catalog.profiles[0].base_urls[0].url,
        "https://example.test/v1"
    );
    assert!(catalog.profiles[0].api_keys.is_empty());
    assert!(
        !serde_json::to_string(&catalog)
            .unwrap()
            .contains("\"apiKey\":")
    );
    assert_eq!(fs::read(&paths.config_file).unwrap(), original);
    assert!(!paths.providers_file.exists());
    assert!(!paths.provider_preferences_file.exists());
}

#[tokio::test]
async fn creating_connection_rejects_drifted_global_bindings_without_panicking_or_writing() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    fs::create_dir_all(&paths.app_data_dir).unwrap();
    fs::write(
        &paths.config_file,
        "model_provider = 'example'\n[model_providers.example]\nname = 'Example'\nbase_url = 'https://example.test/v1'\nwire_api = 'responses'\n",
    )
    .unwrap();
    fs::write(
        &paths.providers_file,
        r#"{"version":1,"providers":{"example":{"apiKey":"test-key-existing-not-real"}}}"#,
    )
    .unwrap();
    let providers = ProviderService::new(paths.clone(), "test");
    let service = providers.connection_service();
    let input = |name: &str| CreateConnectionInput {
        name: name.into(),
        base_url_name: "Primary".into(),
        base_url: "https://connection.test/v1".into(),
        api_key_name: "Primary".into(),
        api_key: "test-key-connection-not-real".into(),
        expected_files: service.list().unwrap().fingerprints,
    };
    service.create(input("First")).await.unwrap();
    let original_config = fs::read(&paths.config_file).unwrap();
    for changed_config in [
        "# externally removed table\nmodel = 'kept'\n",
        "[model_providers]\n",
        "[model_providers.other]\nbase_url = 'https://other.test/v1'\n",
        "[model_providers]\nexample = 'not a table'\n",
        "[model_providers.example]\nname = 'Example'\n",
        "[model_providers.example]\nbase_url = 42\n",
        "[model_providers.example]\nbase_url = 'https://external.test/v1'\n",
    ] {
        fs::write(&paths.config_file, changed_config).unwrap();
        let before = service.list().unwrap();
        let backups = providers.list_backups().unwrap().backups.len();

        let error = service.create(input("Second")).await.unwrap_err();

        assert_eq!(error.code(), "EXTERNAL_MODIFICATION_CONFLICT");
        let after = service.list().unwrap();
        assert_eq!(after.fingerprints, before.fingerprints);
        assert_eq!(
            serde_json::to_value(&after.profiles).unwrap(),
            serde_json::to_value(&before.profiles).unwrap()
        );
        assert_eq!(providers.list_backups().unwrap().backups.len(), backups);
    }

    fs::write(&paths.config_file, original_config).unwrap();
    let created = service.create(input("Second")).await.unwrap();
    assert!(
        created
            .profiles
            .iter()
            .any(|profile| profile.name == "Second")
    );
}
