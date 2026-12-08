use codex_relay_core::infrastructure::path_service::AppPaths;
use codex_relay_core::models::connection::CreateConnectionInput;
use codex_relay_core::models::model_discovery::StartModelDiscoveryInput;
use codex_relay_core::models::model_discovery::{ModelKeyResult, ModelResultStatus};
use codex_relay_core::services::model_discovery_service::ModelDiscoveryService;
use codex_relay_core::services::model_discovery_service::group_model_results;
use codex_relay_core::services::provider_service::ProviderService;

async fn wait_finished(
    service: &ModelDiscoveryService,
    id: &str,
) -> codex_relay_core::models::model_discovery::ModelDiscoveryBatch {
    for _ in 0..300 {
        let batch = service.get(id).unwrap();
        if !batch.running {
            return batch;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("isolated model discovery did not settle");
}

#[tokio::test]
async fn cancellation_and_source_changes_discard_delayed_results() {
    use codex_relay_core::models::connection::SaveConnectionKeysInput;
    use codex_relay_core::models::provider::ProviderApiKeyDraft;
    use std::io::{Read, Write};
    for change_source in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let paths =
            AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let connections = ProviderService::new(paths, "test").connection_service();
        let state = connections
            .create(CreateConnectionInput {
                name: "delayed".into(),
                base_url_name: "url".into(),
                base_url: url,
                api_key_name: "key".into(),
                api_key: "test-key-delayed-not-real".into(),
                expected_files: connections.list().unwrap().fingerprints,
            })
            .await
            .unwrap();
        let profile = state.profiles.into_iter().next().unwrap();
        let (ready, received) = std::sync::mpsc::channel();
        let (release, held) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut bytes = [0; 8192];
            assert!(stream.read(&mut bytes).unwrap() > 0);
            ready.send(()).unwrap();
            held.recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            let body = r#"{"data":[{"id":"late-model"}]}"#;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        });
        let service = ModelDiscoveryService::new(connections.clone());
        let started = service
            .start(StartModelDiscoveryInput {
                connection_id: profile.id.clone(),
                base_url_id: profile.base_urls[0].id.clone(),
                use_proxy: false,
                retry_batch_id: None,
            })
            .unwrap();
        for _ in 0..300 {
            if received.try_recv().is_ok() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        if change_source {
            connections
                .save_keys(SaveConnectionKeysInput {
                    connection_id: profile.id,
                    entries: vec![ProviderApiKeyDraft {
                        id: Some(profile.api_keys[0].id.clone()),
                        name: "key".into(),
                        api_key: "test-key-replaced-not-real".into(),
                    }],
                    expected_files: state.fingerprints,
                })
                .await
                .unwrap();
            assert!(service.get(&started.id).unwrap().stale);
        } else {
            service.cancel(&started.id).unwrap();
        }
        release.send(()).unwrap();
        let completed = wait_finished(&service, &started.id).await;
        assert!(completed.groups.is_empty());
        assert!(
            completed
                .results
                .iter()
                .all(|row| row.status == ModelResultStatus::Cancelled && row.models.is_empty())
        );
        assert_eq!(completed.stale, change_source);
        server.join().unwrap();
    }
}

#[tokio::test]
async fn failed_key_retry_preserves_success_and_never_requests_an_unselected_url() {
    use codex_relay_core::models::connection::{SaveConnectionKeysInput, SaveConnectionUrlsInput};
    use codex_relay_core::models::provider::{ProviderApiKeyDraft, ProviderBaseUrlDraft};
    use std::io::{Read, Write};
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let unselected = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    unselected.set_nonblocking(true).unwrap();
    let url = format!("http://{}/selected", listener.local_addr().unwrap());
    let connections = ProviderService::new(paths, "test").connection_service();
    let state = connections
        .create(CreateConnectionInput {
            name: "retry".into(),
            base_url_name: "selected".into(),
            base_url: url.clone(),
            api_key_name: "one".into(),
            api_key: "test-key-retry-one-not-real".into(),
            expected_files: connections.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let profile = state.profiles.into_iter().next().unwrap();
    let state = connections
        .save_urls(SaveConnectionUrlsInput {
            connection_id: profile.id.clone(),
            name: profile.name.clone(),
            entries: vec![
                ProviderBaseUrlDraft {
                    id: Some(profile.base_urls[0].id.clone()),
                    name: "selected".into(),
                    url,
                },
                ProviderBaseUrlDraft {
                    id: None,
                    name: "unselected".into(),
                    url: format!("http://{}/unused", unselected.local_addr().unwrap()),
                },
            ],
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();
    connections
        .save_keys(SaveConnectionKeysInput {
            connection_id: profile.id.clone(),
            entries: vec![
                ProviderApiKeyDraft {
                    id: Some(profile.api_keys[0].id.clone()),
                    name: "one".into(),
                    api_key: "test-key-retry-one-not-real".into(),
                },
                ProviderApiKeyDraft {
                    id: None,
                    name: "two".into(),
                    api_key: "test-key-retry-two-not-real".into(),
                },
            ],
            expected_files: state.fingerprints,
        })
        .await
        .unwrap();
    let server = std::thread::spawn(move || {
        for index in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut bytes = [0; 8192];
            let count = stream.read(&mut bytes).unwrap();
            let request = String::from_utf8_lossy(&bytes[..count]);
            assert!(request.starts_with("GET /selected/models "));
            assert!(request.contains(if index == 0 {
                "test-key-retry-one-not-real"
            } else {
                "test-key-retry-two-not-real"
            }));
            let status = if index == 1 {
                "401 Unauthorized"
            } else {
                "200 OK"
            };
            let body = if index == 1 {
                "{}"
            } else {
                r#"{"data":[{"id":"model-b"},{"id":"model-a"},{"id":"model-a"}]}"#
            };
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let service = ModelDiscoveryService::new(connections);
    let input = StartModelDiscoveryInput {
        connection_id: profile.id,
        base_url_id: profile.base_urls[0].id.clone(),
        use_proxy: false,
        retry_batch_id: None,
    };
    let first = service
        .start(StartModelDiscoveryInput {
            connection_id: input.connection_id.clone(),
            base_url_id: input.base_url_id.clone(),
            use_proxy: false,
            retry_batch_id: None,
        })
        .unwrap();
    let first = wait_finished(&service, &first.id).await;
    assert_eq!(
        first
            .results
            .iter()
            .filter(|row| row.status == ModelResultStatus::Failed)
            .count(),
        1
    );
    let second = service
        .start(StartModelDiscoveryInput {
            retry_batch_id: Some(first.id),
            ..input
        })
        .unwrap();
    let second = wait_finished(&service, &second.id).await;
    assert_eq!(second.groups.len(), 1);
    assert_eq!(second.groups[0].key_ids.len(), 2);
    assert_eq!(second.groups[0].models, ["model-a", "model-b"]);
    assert!(unselected.accept().is_err());
    server.join().unwrap();
}

#[tokio::test]
async fn discovery_is_explicit_and_targets_the_selected_connection_url() {
    use std::io::{Read, Write};
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::for_test(root.path().join("codex"), root.path().join("relay")).unwrap();
    std::fs::create_dir_all(&paths.codex_home).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/custom/v1", listener.local_addr().unwrap());
    let connections = ProviderService::new(paths.clone(), "test").connection_service();
    let saved = connections
        .create(CreateConnectionInput {
            name: "models".into(),
            base_url_name: "selected".into(),
            base_url: url,
            api_key_name: "one".into(),
            api_key: "test-key-model-one-not-real".into(),
            expected_files: connections.list().unwrap().fingerprints,
        })
        .await
        .unwrap();
    let profile = &saved.profiles[0];
    let before = std::fs::read(&paths.providers_file).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut bytes = [0; 8192];
        let count = stream.read(&mut bytes).unwrap();
        assert!(String::from_utf8_lossy(&bytes[..count]).starts_with("GET /custom/v1/models "));
        let body = r#"{"data":[{"id":"model-one"}]}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    });
    let service = ModelDiscoveryService::new(connections);
    let started = service
        .start(StartModelDiscoveryInput {
            connection_id: profile.id.clone(),
            base_url_id: profile.base_urls[0].id.clone(),
            use_proxy: false,
            retry_batch_id: None,
        })
        .unwrap();
    let mut finished = None;
    for _ in 0..200 {
        let batch = service.get(&started.id).unwrap();
        if !batch.running {
            finished = Some(batch);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let result = finished.unwrap();
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.groups[0].models, ["model-one"]);
    assert!(!serde_json::to_string(&result).unwrap().contains("test-key"));
    assert_eq!(std::fs::read(&paths.providers_file).unwrap(), before);
    server.join().unwrap();
    service.cancel(&started.id).unwrap();
    service.cancel(&started.id).unwrap();
}

#[test]
fn equal_model_sets_group_together_but_failures_and_empty_lists_do_not() {
    let results = vec![
        ModelKeyResult {
            key_id: "one".into(),
            key_name: "one".into(),
            status: ModelResultStatus::Success,
            models: vec!["b".into(), "a".into(), "a".into()],
            message: None,
        },
        ModelKeyResult {
            key_id: "two".into(),
            key_name: "two".into(),
            status: ModelResultStatus::Success,
            models: vec!["a".into(), "b".into()],
            message: None,
        },
        ModelKeyResult {
            key_id: "empty".into(),
            key_name: "empty".into(),
            status: ModelResultStatus::Success,
            models: vec![],
            message: None,
        },
        ModelKeyResult {
            key_id: "failed".into(),
            key_name: "failed".into(),
            status: ModelResultStatus::Failed,
            models: vec![],
            message: Some("失败".into()),
        },
    ];
    let groups = group_model_results(&results);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].models, ["a", "b"]);
    assert_eq!(groups[0].key_ids, ["one", "two"]);
}
