//! 显式运行的官方 CLI 契约验证；默认套件不会探测或执行用户安装。
use super::*;
use crate::infrastructure::codex_process::CodexProcessOutput;
use crate::infrastructure::path_service::AppPaths;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;

struct RecordingBackend {
    roots: Mutex<Vec<PathBuf>>,
    inner: SystemCodexProcessBackend,
}

impl CodexProcessBackend for RecordingBackend {
    fn run(
        &self,
        invocation: CodexInvocation,
        timeout: Duration,
        cancel: watch::Receiver<bool>,
    ) -> Pin<Box<dyn Future<Output = Result<CodexProcessOutput, CodexProcessError>> + Send>> {
        let env_path = |key: &str| {
            PathBuf::from(
                &invocation
                    .env
                    .iter()
                    .find(|(name, _)| name == key)
                    .expect("缺少隔离环境覆盖")
                    .1,
            )
        };
        let home = env_path("CODEX_HOME");
        let root = home.parent().unwrap().to_path_buf();
        assert!(
            root.canonicalize()
                .unwrap()
                .starts_with(std::env::temp_dir().canonicalize().unwrap())
        );
        for name in [
            "HOME",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "CODEX_SQLITE_HOME",
            "TEMP",
            "TMP",
            "CODEX_RELAY_CODEX_HOME",
            "CODEX_RELAY_APP_DATA_DIR",
        ] {
            assert!(env_path(name).starts_with(&root), "隔离路径超出本次临时根");
        }
        self.roots.lock().unwrap().push(root.clone());
        let profile = env_path("USERPROFILE");
        fs::create_dir_all(profile.join(".codex")).unwrap();
        fs::write(profile.join(".codex/sentinel"), b"default-state-unchanged").unwrap();
        fs::write(home.join("config.toml"), b"invalid = [\n").unwrap();
        let phase = if invocation
            .args
            .first()
            .is_some_and(|arg| arg == "--version")
        {
            "version"
        } else if invocation.args.iter().any(|arg| arg == "--help") {
            "help"
        } else {
            "exec"
        };
        let started = Instant::now();
        let run = self.inner.run(invocation, timeout, cancel);
        Box::pin(async move {
            let result = run.await;
            println!(
                "phase={phase} elapsed_ms={} outcome={:?}",
                started.elapsed().as_millis(),
                result.as_ref().map(|output| output.exit_code)
            );
            if let Ok(output) = &result
                && output.exit_code != Some(0)
            {
                let diagnostic = String::from_utf8_lossy(&output.stderr);
                let category = if diagnostic.contains("model_catalog_json") {
                    "catalog"
                } else if diagnostic.contains("config") {
                    "config"
                } else if !diagnostic.trim().is_empty() {
                    "stderr"
                } else {
                    "jsonl_failure"
                };
                println!(
                    "failure_category={category} stdout_bytes={} stderr_bytes={}",
                    output.stdout.len(),
                    output.stderr.len()
                );
            }
            assert_eq!(
                fs::read(home.join("config.toml")).unwrap(),
                b"invalid = [\n"
            );
            assert_eq!(
                fs::read(profile.join(".codex/sentinel")).unwrap(),
                b"default-state-unchanged"
            );
            assert!(!home.join("auth.json").exists());
            result
        })
    }
}

fn checked_executable() -> PathBuf {
    let requested =
        PathBuf::from(std::env::var_os("CODEX_RELAY_TEST_CLI").expect("必须显式选择独立临时 CLI"));
    let temp = std::env::temp_dir().canonicalize().unwrap();
    assert!(
        requested.is_absolute() && requested.starts_with(std::env::temp_dir()),
        "禁止选择系统临时目录以外的 CLI"
    );
    let path = requested.canonicalize().unwrap();
    assert!(path.starts_with(&temp), "CLI 链接不得逃逸临时目录");
    let expected = std::env::var("CODEX_RELAY_TEST_CLI_SHA256").expect("必须提供官方二进制摘要");
    assert!(expected.len() == 64 && expected.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let mut file = fs::File::open(&path).unwrap();
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 65536];
    loop {
        let count = file.read(&mut bytes).unwrap();
        if count == 0 {
            break;
        }
        hash.update(&bytes[..count]);
    }
    let actual = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(actual, expected.to_ascii_lowercase(), "独立 CLI 摘要不匹配");
    path
}

fn normal_sse() -> String {
    let item = json!({"type":"message", "id":"msg_test", "role":"assistant", "status":"completed", "content":[{"type":"output_text","text":"CODEX_RELAY_OK","annotations":[]}]});
    [
        json!({"type":"response.created","response":{"id":"resp_test","status":"in_progress","output":[]}}),
        json!({"type":"response.output_item.added","output_index":0,"item":{"type":"message","id":"msg_test","role":"assistant","status":"in_progress","content":[]}}),
        json!({"type":"response.output_text.delta","item_id":"msg_test","output_index":0,"content_index":0,"delta":"CODEX_RELAY_OK"}),
        json!({"type":"response.output_item.done","output_index":0,"item":item}),
        json!({"type":"response.completed","response":{"id":"resp_test","status":"completed","output":[item],"usage":{"input_tokens":1,"output_tokens":1,"total_tokens":2,"input_tokens_details":{"cached_tokens":0},"output_tokens_details":{"reasoning_tokens":0}}}}),
    ].iter().map(|event| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap())).collect()
}

async fn mock_upstream(
    listener: tokio::net::TcpListener,
    scenario: &'static str,
    reached: Arc<Notify>,
) -> usize {
    let (mut stream, _) = tokio::time::timeout(Duration::from_secs(20), listener.accept())
        .await
        .expect("未收到本机 Provider 请求")
        .unwrap();
    let mut bytes = Vec::new();
    let header_end;
    loop {
        let mut block = [0u8; 4096];
        let count = stream.read(&mut block).await.unwrap();
        assert!(count > 0 && bytes.len() < 256 * 1024);
        bytes.extend_from_slice(&block[..count]);
        if let Some(offset) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
            header_end = offset + 4;
            break;
        }
    }
    let header = String::from_utf8(bytes[..header_end].to_vec()).unwrap();
    assert!(
        header
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key-target-not-real")
    );
    assert!(!header.contains(GATEWAY_API_KEY));
    let length = header
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .unwrap()
        .1
        .trim()
        .parse::<usize>()
        .unwrap();
    assert!(length < 256 * 1024);
    while bytes.len() < header_end + length {
        let mut block = [0u8; 4096];
        let count = stream.read(&mut block).await.unwrap();
        assert!(count > 0);
        bytes.extend_from_slice(&block[..count]);
    }
    let body: Value = serde_json::from_slice(&bytes[header_end..header_end + length]).unwrap();
    assert_eq!(body["model"], "gpt-5.6-sol");
    assert!(
        body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .all(|tool| tool["type"] == "function"
                && matches!(tool["name"].as_str(), Some("update_plan" | "view_image")))
    );
    reached.notify_one();
    if scenario == "cancel" {
        let mut byte = [0];
        let _ = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut byte)).await;
        return 1;
    }
    let (status, content_type, body) = match scenario {
        "tool" => ("200 OK", "text/event-stream", "event: response.output_item.added\ndata: {\"type\":\"response.output_item.added\",\"item\":{\"type\":\"function_call\",\"name\":\"view_image\"}}\n\n".into()),
        "incomplete" => ("200 OK", "text/event-stream", "event: response.created\ndata: {\"type\":\"response.created\",\"response\":{\"id\":\"incomplete\"}}\n\n".into()),
        "http" => ("401 Unauthorized", "application/json", "{\"error\":\"mock authentication failure\"}".into()),
        _ => ("200 OK", "text/event-stream", normal_sse()),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await.unwrap();
    let _ = stream.shutdown().await;
    1
}

#[tokio::test]
#[ignore = "仅使用显式临时官方 CLI 与 SHA-256 运行，默认套件不接触用户安装"]
async fn official_cli_runs_complete_service_contract() {
    let executable = checked_executable();
    let selected = std::env::var("CODEX_RELAY_TEST_CASE").ok();
    assert!(
        selected.as_deref().is_none_or(|value| matches!(
            value,
            "normal" | "tool" | "http" | "incomplete" | "cancel"
        )),
        "未知官方 CLI 验证场景"
    );
    let repeat = std::env::var("CODEX_RELAY_TEST_REPEAT")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 5);
    for (scenario, expected) in [
        ("normal", "CODEX_COMPATIBILITY_PASSED"),
        ("tool", "CODEX_TOOL_CALL_BLOCKED"),
        ("http", "CODEX_PROVIDER_HTTP_FAILED"),
        ("incomplete", "CODEX_PROVIDER_RESPONSE_INVALID"),
        ("cancel", "PROVIDER_TEST_CANCELLED"),
    ]
    .into_iter()
    .cycle()
    .take(5 * repeat)
    {
        if let Some(selected) = &selected
            && selected != scenario
        {
            continue;
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let reached = Arc::new(Notify::new());
        let upstream = tokio::spawn(mock_upstream(listener, scenario, reached.clone()));
        let directory = tempfile::tempdir().unwrap();
        let paths = AppPaths::for_test(
            directory.path().join("codex"),
            directory.path().join("relay"),
        )
        .unwrap();
        fs::create_dir_all(&paths.codex_home).unwrap();
        fs::create_dir_all(&paths.app_data_dir).unwrap();
        super::tests::write_provider_state(&paths, &format!("http://{address}/v1"));
        let config_before = fs::read(&paths.config_file).unwrap();
        let auth_before = fs::read(&paths.auth_file).unwrap();
        let backend = Arc::new(RecordingBackend {
            roots: Mutex::new(Vec::new()),
            inner: SystemCodexProcessBackend::default(),
        });
        let runtime = SystemCodexRuntime {
            backend: backend.clone(),
            executable_override: Some(executable.clone()),
        };
        let service = ProviderAvailabilityService::with_codex_runtime(
            ProviderService::new(paths.clone(), "test"),
            SettingsService::new(paths.clone()),
            "test",
            Arc::new(runtime),
        );
        let request_id = Uuid::new_v4();
        let executing = service.clone();
        let mut task =
            tokio::spawn(
                async move { executing.test_codex("provider-a", request_id, false).await },
            );
        if scenario == "cancel" {
            tokio::select! {
                _ = reached.notified() => { assert!(service.cancel(request_id).unwrap()); }
                early = &mut task => {
                    upstream.abort();
                    let result = early.unwrap().unwrap();
                    panic!("cancel scenario ended before upstream: code={} diagnostics={:?}", result.code, result.codex_diagnostics);
                }
                _ = tokio::time::sleep(Duration::from_secs(20)) => {
                    let _ = service.cancel(request_id);
                    let result = task.await.unwrap().unwrap();
                    upstream.abort();
                    panic!("cancel scenario never reached upstream: code={} diagnostics={:?}", result.code, result.codex_diagnostics);
                }
            }
        }
        let result = tokio::time::timeout(Duration::from_secs(30), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(
            result.code, expected,
            "scenario={scenario}, stage={:?}",
            result.codex_diagnostics
        );
        assert!(result.codex_version.is_some());
        assert_eq!(
            result.codex_diagnostics.as_ref().unwrap().stage,
            if scenario == "normal" {
                CodexTestStage::Completed
            } else {
                CodexTestStage::Provider
            }
        );
        assert_eq!(upstream.await.unwrap(), 1);
        assert_eq!(fs::read(&paths.config_file).unwrap(), config_before);
        assert_eq!(fs::read(&paths.auth_file).unwrap(), auth_before);
        assert!(!paths.settings_file.exists());
        let roots = backend.roots.lock().unwrap();
        assert_eq!(roots.len(), 4, "版本、帮助、预检、真实回合各一次");
        assert!(
            roots.iter().all(|root| !root.exists()),
            "运行目录必须显式清理"
        );
        println!(
            "version={} scenario={} code={} duration_ms={} isolated=true cleaned=true",
            result.codex_version.unwrap(),
            scenario,
            result.code,
            result.duration_ms
        );
    }
}
