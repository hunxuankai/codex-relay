use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::user_environment::{
    UserEnvironment, UserValue, test_environment::TestEnvironment,
};
use crate::models::connection::*;
use crate::models::model_discovery::StartModelDiscoveryInput;
use crate::models::model_groups::{ModelGroupChoice, PrepareModelGroupsInput};
use crate::models::provider::ProviderApiKeyDraft;
use crate::services::group_launch_service::GroupLaunchService;
use crate::services::model_discovery_service::ModelDiscoveryService;
use crate::services::provider_service::ProviderService;
use std::{
    fs,
    io::{Read, Write},
    sync::Arc,
};

#[tokio::test]
async fn group_preview_is_read_only_and_apply_creates_one_profile_with_safe_model_command() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = [0; 4096];
            let count = stream.read(&mut bytes).unwrap();
            assert!(count > 0);
            let body = r#"{"data":[{"id":"vendor/model-a"}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
    });
    let mut connections = ProviderService::new(paths.clone(), "test").connection_service();
    let environment = Arc::new(TestEnvironment::default());
    connections.environment = environment.clone();
    let catalog = connections
        .create(CreateConnectionInput {
            name: "group".into(),
            base_url_name: "url".into(),
            base_url: url,
            api_key_name: "key".into(),
            api_key: "test-key-group-not-real".into(),
            expected_files: connections.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let profile = &catalog.profiles[0];
    let catalog = connections
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "key".into(),
                    api_key: "test-key-group-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: None,
                    name: "second".into(),
                    api_key: "test-key-group-second-not-real".into(),
                },
            ],
            expected_files: catalog.fingerprints.clone(),
        })
        .await
        .unwrap();
    let profile = &catalog.profiles[0];
    let discovery = ModelDiscoveryService::new(connections.clone());
    let started = discovery
        .start(StartModelDiscoveryInput {
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            use_proxy: false,
            retry_batch_id: None,
        })
        .unwrap();
    let mut completed = None;
    for _ in 0..200 {
        let batch = discovery.get(&started.id).unwrap();
        if !batch.running {
            completed = Some(batch);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let completed = completed.unwrap();
    let group = &completed.groups[0];
    assert_eq!(completed.groups.len(), 1);
    assert_eq!(group.key_ids.len(), 2);
    let choice = ModelGroupChoice {
        auth_mode: None,
        group_id: group.id.clone(),
        profile_name: "group-one".into(),
        key_id: group.key_ids[1].clone(),
        model: "vendor/model-a".into(),
        reuse_existing: false,
    };
    let service = GroupLaunchService::new(discovery);
    for (key_id, model, name) in [
        ("unknown", "vendor/model-a", "safe"),
        (group.key_ids[0].as_str(), "x; exit", "safe"),
        (group.key_ids[0].as_str(), "vendor/model-a", "../outside"),
    ] {
        assert!(
            service
                .prepare(PrepareModelGroupsInput {
                    batch_id: completed.id.clone(),
                    choices: vec![ModelGroupChoice {
                        key_id: key_id.into(),
                        model: model.into(),
                        profile_name: name.into(),
                        ..choice.clone()
                    }]
                })
                .is_err()
        );
    }
    fs::write(
        paths.codex_home.join("external.config.toml"),
        b"# user-owned\n",
    )
    .unwrap();
    let external_error = service
        .prepare(PrepareModelGroupsInput {
            batch_id: completed.id.clone(),
            choices: vec![ModelGroupChoice {
                profile_name: "external".into(),
                reuse_existing: true,
                ..choice.clone()
            }],
        })
        .err()
        .unwrap();
    assert_eq!(external_error.code(), "MODEL_PROFILE_NAME_CONFLICT");
    assert!(external_error.public_message().contains("external"));
    assert!(
        external_error
            .public_message()
            .contains("不属于模型分组受管配置")
    );
    assert_eq!(
        fs::read(paths.codex_home.join("external.config.toml")).unwrap(),
        b"# user-owned\n"
    );
    let plan = service
        .prepare(PrepareModelGroupsInput {
            batch_id: completed.id.clone(),
            choices: vec![choice.clone()],
        })
        .unwrap();
    assert!(!paths.codex_home.join("group-one.config.toml").exists());
    assert_eq!(service.saved().unwrap().len(), 0);
    let saved = service.apply(&plan.id).await.unwrap();
    assert_eq!(saved.len(), 1);
    assert!(
        environment
            .user_value(&super::connection_state::profile_variable("group-one"))
            .unwrap()
            == UserValue::Missing
    );
    assert!(paths.codex_home.join("group-one.config.toml").exists());
    let command = service.command("group-one", "vendor/model-a").unwrap();
    assert_eq!(command, "codex -p group-one -m vendor/model-a");
    assert!(
        fs::read_to_string(paths.codex_home.join("group-one.config.toml"))
            .unwrap()
            .contains("experimental_bearer_token")
    );
    assert!(service.command("group-one", "x; exit").is_err());
    let managed_without_confirm = service
        .prepare(PrepareModelGroupsInput {
            batch_id: completed.id.clone(),
            choices: vec![choice.clone()],
        })
        .err()
        .unwrap();
    assert_eq!(
        managed_without_confirm.code(),
        "MODEL_PROFILE_NAME_CONFLICT"
    );
    assert!(
        managed_without_confirm
            .public_message()
            .contains("group-one")
    );
    assert!(
        managed_without_confirm
            .public_message()
            .contains("确认更新已有受管 Profile")
    );
    let mut reused = choice;
    reused.reuse_existing = true;
    let plan2 = service
        .prepare(PrepareModelGroupsInput {
            batch_id: completed.id,
            choices: vec![reused.clone()],
        })
        .unwrap();
    service.apply(&plan2.id).await.unwrap();
    reused.auth_mode = Some(crate::models::cli_profile::ProfileAuthMode::EnvKey);
    reused.key_id = group.key_ids[0].clone();
    for key_id in group.key_ids.iter().take(2) {
        reused.key_id = key_id.clone();
        let plan = service
            .prepare(PrepareModelGroupsInput {
                batch_id: started.id.clone(),
                choices: vec![reused.clone()],
            })
            .unwrap();
        service.apply(&plan.id).await.unwrap();
    }
    assert_eq!(
        connections.list().unwrap().cli_bindings["group-one"].auth_mode,
        Some(crate::models::cli_profile::ProfileAuthMode::EnvKey)
    );
    #[cfg(windows)]
    {
        let case_error = service
            .prepare(PrepareModelGroupsInput {
                batch_id: started.id.clone(),
                choices: vec![ModelGroupChoice {
                    profile_name: "Group-One".into(),
                    reuse_existing: true,
                    ..reused.clone()
                }],
            })
            .err()
            .unwrap();
        assert_eq!(case_error.code(), "MODEL_PROFILE_NAME_CONFLICT");
        assert!(case_error.public_message().contains("Group-One"));
        assert!(case_error.public_message().contains("group-one"));
    }
    let group_one_path = paths.codex_home.join("group-one.config.toml");
    let original_profile_bytes = fs::read(&group_one_path).unwrap();
    fs::write(
        &group_one_path,
        [original_profile_bytes.as_slice(), b"\n# external edit\n"].concat(),
    )
    .unwrap();
    let drift_error = service
        .prepare(PrepareModelGroupsInput {
            batch_id: started.id.clone(),
            choices: vec![reused.clone()],
        })
        .err()
        .unwrap();
    assert_eq!(drift_error.code(), "EXTERNAL_MODIFICATION_CONFLICT");
    assert!(drift_error.public_message().contains("group-one"));
    assert!(drift_error.public_message().contains("外部修改"));
    fs::write(&group_one_path, &original_profile_bytes).unwrap();
    let restarted = GroupLaunchService::new(ModelDiscoveryService::new(connections.clone()));
    assert_eq!(restarted.saved().unwrap().len(), 1);
    assert_eq!(
        restarted.command("group-one", "vendor/model-a").unwrap(),
        command
    );
    let before_copy = fs::read(&paths.provider_preferences_file).unwrap();
    restarted.command("group-one", "vendor/model-a").unwrap();
    assert_eq!(
        fs::read(&paths.provider_preferences_file).unwrap(),
        before_copy
    );
    let current = connections.list().unwrap();
    connections
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "key".into(),
                    api_key: "test-key-group-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[1].id.clone()),
                    name: "second".into(),
                    api_key: "test-key-group-renewed-not-real".into(),
                },
            ],
            expected_files: current.fingerprints,
        })
        .await
        .unwrap();
    assert!(restarted.saved().unwrap()[0].stale);
    assert!(restarted.command("group-one", "vendor/model-a").is_err());
    assert!(paths.codex_home.join("group-one.config.toml").exists());
    assert!(service.apply(&plan.id).await.is_err());
    server.join().unwrap();
}

struct FailSecondProfile;
impl super::transaction_service::FileOps for FailSecondProfile {
    fn read_optional(
        &self,
        path: &std::path::Path,
    ) -> Result<Option<Vec<u8>>, crate::error::AppError> {
        super::transaction_service::StdFileOps.read_optional(path)
    }
    fn write(
        &self,
        path: &std::path::Path,
        bytes: &[u8],
        kind: super::transaction_service::ManagedFileKind,
        phase: super::transaction_service::WritePhase,
    ) -> Result<(), crate::error::AppError> {
        if phase == super::transaction_service::WritePhase::Forward
            && path
                .file_name()
                .is_some_and(|name| name == "two.config.toml")
        {
            return Err(crate::error::AppError::new(
                "TEST_PROFILE_WRITE",
                "测试失败",
                "injected second profile failure",
            ));
        }
        super::transaction_service::StdFileOps.write(path, bytes, kind, phase)
    }
    fn remove_if_exists(
        &self,
        path: &std::path::Path,
        kind: super::transaction_service::ManagedFileKind,
        phase: super::transaction_service::WritePhase,
    ) -> Result<(), crate::error::AppError> {
        super::transaction_service::StdFileOps.remove_if_exists(path, kind, phase)
    }
}

#[tokio::test]
async fn applying_two_groups_rolls_back_all_files_and_variables_when_second_profile_fails() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for model in ["model-a", "model-b"] {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut bytes = [0; 8192];
            assert!(stream.read(&mut bytes).unwrap() > 0);
            let body = format!(r#"{{"data":[{{"id":"{model}"}}]}}"#);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let environment = Arc::new(TestEnvironment::default());
    let mut connections =
        ProviderService::with_file_ops(paths.clone(), "test", Arc::new(FailSecondProfile))
            .connection_service();
    connections.environment = environment.clone();
    let catalog = connections
        .create(CreateConnectionInput {
            name: "two-groups".into(),
            base_url_name: "url".into(),
            base_url: url,
            api_key_name: "one".into(),
            api_key: "test-key-two-groups-one-not-real".into(),
            expected_files: connections.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let profile = &catalog.profiles[0];
    connections
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "one".into(),
                    api_key: "test-key-two-groups-one-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: None,
                    name: "two".into(),
                    api_key: "test-key-two-groups-two-not-real".into(),
                },
            ],
            expected_files: catalog.fingerprints.clone(),
        })
        .await
        .unwrap();
    let discovery = ModelDiscoveryService::new(connections);
    let batch = discovery
        .start(StartModelDiscoveryInput {
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            use_proxy: false,
            retry_batch_id: None,
        })
        .unwrap();
    let mut batch = discovery.get(&batch.id).unwrap();
    for _ in 0..300 {
        if !batch.running {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        batch = discovery.get(&batch.id).unwrap();
    }
    assert_eq!(batch.groups.len(), 2);
    let choices = batch
        .groups
        .iter()
        .zip(["one", "two"])
        .map(|(group, name)| ModelGroupChoice {
            auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::EnvKey),
            group_id: group.id.clone(),
            profile_name: name.into(),
            key_id: group.key_ids[0].clone(),
            model: group.models[0].clone(),
            reuse_existing: false,
        })
        .collect();
    let service = GroupLaunchService::new(discovery);
    let duplicate_choices: Vec<_> = batch
        .groups
        .iter()
        .map(|group| ModelGroupChoice {
            auth_mode: Some(crate::models::cli_profile::ProfileAuthMode::BearerToken),
            group_id: group.id.clone(),
            profile_name: "same-name".into(),
            key_id: group.key_ids[0].clone(),
            model: group.models[0].clone(),
            reuse_existing: false,
        })
        .collect();
    let duplicate_error = service
        .prepare(PrepareModelGroupsInput {
            batch_id: batch.id.clone(),
            choices: duplicate_choices,
        })
        .err()
        .unwrap();
    assert_eq!(duplicate_error.code(), "MODEL_PROFILE_NAME_CONFLICT");
    assert!(duplicate_error.public_message().contains("same-name"));
    assert!(duplicate_error.public_message().contains("重名"));
    let before = fs::read(&paths.provider_preferences_file).unwrap();
    let plan = service
        .prepare(PrepareModelGroupsInput {
            batch_id: batch.id,
            choices,
        })
        .unwrap();
    assert_eq!(
        service.apply(&plan.id).await.err().unwrap().code(),
        "TRANSACTION_FAILED_ROLLED_BACK"
    );
    for name in ["one", "two"] {
        assert!(
            !paths
                .codex_home
                .join(format!("{name}.config.toml"))
                .exists()
        );
        assert!(
            environment
                .user_value(&super::connection_state::profile_variable(name))
                .unwrap()
                == UserValue::Missing
        );
    }
    assert_eq!(fs::read(&paths.provider_preferences_file).unwrap(), before);
    assert!(service.saved().unwrap().is_empty());
    server.join().unwrap();
}

#[tokio::test]
async fn recreating_deleted_cli_bound_profile_succeeds_without_clobbering_retired_env() {
    use crate::models::cli_profile::ProfileAuthMode;

    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for model in ["gpt-6.1-sol", "gpt-6-astra"] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = [0; 4096];
            assert!(stream.read(&mut bytes).unwrap() > 0);
            let body = format!(r#"{{"data":[{{"id":"{model}"}}]}}"#);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });

    let environment = Arc::new(TestEnvironment::default());
    let mut connections = ProviderService::new(paths.clone(), "test").connection_service();
    connections.environment = environment.clone();
    let catalog = connections
        .create(CreateConnectionInput {
            name: "xingchi-conn".into(),
            base_url_name: "primary".into(),
            base_url: url,
            api_key_name: "key-one".into(),
            api_key: "test-key-xingchi-one-not-real".into(),
            expected_files: connections.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let profile = &catalog.profiles[0];
    let catalog = connections
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "key-one".into(),
                    api_key: "test-key-xingchi-one-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: None,
                    name: "key-two".into(),
                    api_key: "test-key-xingchi-two-not-real".into(),
                },
            ],
            expected_files: catalog.fingerprints.clone(),
        })
        .await
        .unwrap();
    let profile = &catalog.profiles[0];

    // 先把两个已存在的 CLI Profile 分别以 Token 和 EnvKey 模式关联到连接档案，然后模拟用户删除磁盘文件。
    let token_path = paths.codex_home.join("xingchi.config.toml");
    let env_path = paths.codex_home.join("xingchi2.config.toml");
    fs::write(&token_path, "# old manual token profile\n").unwrap();
    fs::write(&env_path, "# old manual env profile\n").unwrap();
    let after_token_bind = connections
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::BearerToken),
            target: "xingchi".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: catalog.fingerprints.clone(),
        })
        .await
        .unwrap();
    let after_env_bind = connections
        .bind_cli(BindConnectionInput {
            auth_mode: Some(ProfileAuthMode::EnvKey),
            target: "xingchi2".into(),
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            api_key_id: profile.api_keys[0].id.clone(),
            expected_files: after_token_bind.fingerprints,
        })
        .await
        .unwrap();
    let retired_env_var = after_env_bind.cli_bindings["xingchi2"]
        .variable
        .clone()
        .unwrap();
    assert!(
        environment.user_value(&retired_env_var).unwrap()
            == UserValue::text("test-key-xingchi-one-not-real")
    );
    fs::remove_file(&token_path).unwrap();
    fs::remove_file(&env_path).unwrap();

    // 在文件已删除但 cli_bindings 仍残留旧记录时，通过模型分组新建同名 Profile 应成功，且不覆写遗留环境变量。
    let discovery = ModelDiscoveryService::new(connections.clone());
    let started = discovery
        .start(StartModelDiscoveryInput {
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            use_proxy: false,
            retry_batch_id: None,
        })
        .unwrap();
    let mut batch = discovery.get(&started.id).unwrap();
    for _ in 0..300 {
        if !batch.running {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        batch = discovery.get(&started.id).unwrap();
    }
    assert_eq!(batch.groups.len(), 2);

    let group_one = batch
        .groups
        .iter()
        .find(|group| group.models == ["gpt-6.1-sol"])
        .unwrap();
    let group_two = batch
        .groups
        .iter()
        .find(|group| group.models == ["gpt-6-astra"])
        .unwrap();
    let service = GroupLaunchService::new(discovery);
    let plan = service
        .prepare(PrepareModelGroupsInput {
            batch_id: batch.id,
            choices: vec![
                ModelGroupChoice {
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    group_id: group_one.id.clone(),
                    profile_name: "xingchi".into(),
                    key_id: group_one.key_ids[0].clone(),
                    model: "gpt-6.1-sol".into(),
                    reuse_existing: false,
                },
                ModelGroupChoice {
                    auth_mode: Some(ProfileAuthMode::EnvKey),
                    group_id: group_two.id.clone(),
                    profile_name: "xingchi2".into(),
                    key_id: group_two.key_ids[0].clone(),
                    model: "gpt-6-astra".into(),
                    reuse_existing: false,
                },
            ],
        })
        .unwrap();
    let saved = service.apply(&plan.id).await.unwrap();
    assert_eq!(saved.len(), 2);
    assert!(token_path.exists());
    assert!(env_path.exists());
    assert_eq!(
        service.command("xingchi", "gpt-6.1-sol").unwrap(),
        "codex -p xingchi -m gpt-6.1-sol"
    );
    assert_eq!(
        service.command("xingchi2", "gpt-6-astra").unwrap(),
        "codex -p xingchi2 -m gpt-6-astra"
    );
    let updated = connections.list().unwrap();
    let fresh_env_var = updated.cli_bindings["xingchi2"].variable.clone().unwrap();
    assert_ne!(fresh_env_var, retired_env_var);
    assert!(
        environment.user_value(&retired_env_var).unwrap()
            == UserValue::text("test-key-xingchi-one-not-real")
    );
    assert!(
        environment.user_value(&fresh_env_var).unwrap()
            == UserValue::text("test-key-xingchi-two-not-real")
    );
    server.join().unwrap();
}

#[tokio::test]
async fn same_model_group_can_spawn_multiple_profiles_for_different_keys() {
    use crate::models::cli_profile::ProfileAuthMode;
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    fs::create_dir_all(&paths.codex_home).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for index in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = [0; 4096];
            let count = stream.read(&mut bytes).unwrap();
            assert!(count > 0);
            let body = if index == 0 {
                r#"{"data":[{"id":"gpt-6-astra"},{"id":"gpt-6.1-sol"}]}"#
            } else {
                r#"{"data":[{"id":"gpt-6.1-sol"},{"id":"gpt-6-astra"}]}"#
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
    });
    let environment = Arc::new(TestEnvironment::default());
    let mut connections = ProviderService::new(paths.clone(), "test").connection_service();
    connections.environment = environment;
    let initial = connections.list().unwrap();
    let created = connections
        .create(CreateConnectionInput {
            name: "ParallelVendor".into(),
            base_url_name: "主地址".into(),
            base_url: url,
            api_key_name: "主号".into(),
            api_key: "test-key-shared-one-not-real".into(),
            expected_files: initial.fingerprints,
        })
        .await
        .unwrap();
    let profile = created
        .profiles
        .iter()
        .find(|item| item.name == "ParallelVendor")
        .unwrap();
    let with_two = connections
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "主号".into(),
                    api_key: "test-key-shared-one-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: None,
                    name: "副号".into(),
                    api_key: "test-key-shared-two-not-real".into(),
                },
            ],
            expected_files: created.fingerprints,
        })
        .await
        .unwrap();
    let profile = with_two
        .profiles
        .iter()
        .find(|item| item.name == "ParallelVendor")
        .unwrap();
    let discovery = ModelDiscoveryService::new(connections.clone());
    let started = discovery
        .start(StartModelDiscoveryInput {
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            use_proxy: false,
            retry_batch_id: None,
        })
        .unwrap();
    let mut batch = discovery.get(&started.id).unwrap();
    for _ in 0..300 {
        if !batch.running {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        batch = discovery.get(&started.id).unwrap();
    }
    assert_eq!(batch.groups.len(), 1);
    let group = &batch.groups[0];
    assert_eq!(group.key_ids.len(), 2);

    let service = GroupLaunchService::new(discovery);
    // 同一分组内重复选择同一把 Key 必须拒绝
    let dup_key = service
        .prepare(PrepareModelGroupsInput {
            batch_id: batch.id.clone(),
            choices: vec![
                ModelGroupChoice {
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    group_id: group.id.clone(),
                    profile_name: "pv-a".into(),
                    key_id: group.key_ids[0].clone(),
                    model: "gpt-6-astra".into(),
                    reuse_existing: false,
                },
                ModelGroupChoice {
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    group_id: group.id.clone(),
                    profile_name: "pv-b".into(),
                    key_id: group.key_ids[0].clone(),
                    model: "gpt-6.1-sol".into(),
                    reuse_existing: false,
                },
            ],
        })
        .err()
        .unwrap();
    assert_eq!(dup_key.code(), "INVALID_CONNECTION_REFERENCE");

    // 同一分组内为两把不同 Key 分别生成独立 Profile
    let plan = service
        .prepare(PrepareModelGroupsInput {
            batch_id: batch.id,
            choices: vec![
                ModelGroupChoice {
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    group_id: group.id.clone(),
                    profile_name: "pv-main".into(),
                    key_id: group.key_ids[0].clone(),
                    model: "gpt-6-astra".into(),
                    reuse_existing: false,
                },
                ModelGroupChoice {
                    auth_mode: Some(ProfileAuthMode::BearerToken),
                    group_id: group.id.clone(),
                    profile_name: "pv-alt".into(),
                    key_id: group.key_ids[1].clone(),
                    model: "gpt-6.1-sol".into(),
                    reuse_existing: false,
                },
            ],
        })
        .unwrap();
    let saved = service.apply(&plan.id).await.unwrap();
    assert_eq!(saved.len(), 2);
    assert!(
        fs::read_to_string(paths.codex_home.join("pv-main.config.toml"))
            .unwrap()
            .contains("test-key-shared-one-not-real")
    );
    assert!(
        fs::read_to_string(paths.codex_home.join("pv-alt.config.toml"))
            .unwrap()
            .contains("test-key-shared-two-not-real")
    );
    assert_eq!(
        service.command("pv-main", "gpt-6-astra").unwrap(),
        "codex -p pv-main -m gpt-6-astra"
    );
    assert_eq!(
        service.command("pv-alt", "gpt-6.1-sol").unwrap(),
        "codex -p pv-alt -m gpt-6.1-sol"
    );
    server.join().unwrap();
}
