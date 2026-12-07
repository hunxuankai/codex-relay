//! 研究用入口：仅在临时 example 位置编译，不修改正式版本门禁。
#![allow(dead_code, unused_imports)]
#[path = "../src/error.rs"]
pub mod error;
#[path = "../src/infrastructure/mod.rs"]
pub mod infrastructure;
#[path = "../src/models/mod.rs"]
pub mod models;

use infrastructure::codex_jsonl::{parse_codex_jsonl, validate_codex_exit, validate_codex_stderr};
use infrastructure::codex_preflight::{
    CodexPreflightServer, PREFLIGHT_API_KEY, PreflightExpectation,
};
use infrastructure::codex_process::{ProcessInvocation, ProcessOutput, SafeProcessRunner};
use infrastructure::codex_runner::{
    CodexInvocation, CodexInvocationOptions, CodexTempLayout,
    build_invocation_with_key_and_executable, check_managed_requirements,
    default_managed_requirements_path, is_supported_codex_version, write_model_catalog,
};
use models::provider_availability::ProviderAvailabilityTarget;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::watch;

const MODEL: &str = "gpt-5.6-sol";

fn safe_text(bytes: &[u8], root: &Path) -> String {
    infrastructure::safe_log::redact(&String::from_utf8_lossy(bytes))
        .replace(root.to_string_lossy().as_ref(), "<experiment>")
        .replace(PREFLIGHT_API_KEY, "<test-key>")
        .chars()
        .take(6000)
        .collect()
}

fn isolated_env(layout: &CodexTempLayout) -> Vec<(OsString, OsString)> {
    let root = layout.home().parent().unwrap();
    let profile = root.join("profile");
    let local = profile.join("AppData/Local");
    let roaming = profile.join("AppData/Roaming");
    let temp = root.join("tmp");
    for directory in [&profile, &local, &roaming, &temp] {
        std::fs::create_dir_all(directory).unwrap();
    }
    let mut env = Vec::new();
    for name in ["SYSTEMROOT", "WINDIR", "COMSPEC", "PATHEXT", "ProgramData"] {
        if let Some(value) = std::env::var_os(name) {
            env.push((name.into(), value));
        }
    }
    let windows = PathBuf::from(std::env::var_os("SYSTEMROOT").unwrap());
    env.push(("PATH".into(), windows.join("System32").into_os_string()));
    for (name, path) in [
        ("HOME", profile.clone()),
        ("USERPROFILE", profile),
        ("LOCALAPPDATA", local),
        ("APPDATA", roaming),
        ("TEMP", temp.clone()),
        ("TMP", temp),
        ("CODEX_HOME", layout.home().to_path_buf()),
        ("CODEX_SQLITE_HOME", layout.sqlite_home().to_path_buf()),
        ("CODEX_RELAY_CODEX_HOME", layout.home().to_path_buf()),
        ("CODEX_RELAY_APP_DATA_DIR", root.join("relay")),
    ] {
        env.push((name.into(), path.into_os_string()));
    }
    env
}

async fn execute(
    invocation: CodexInvocation,
    layout: &CodexTempLayout,
) -> Result<ProcessOutput, String> {
    let (_sender, cancel) = watch::channel(false);
    let mut env = isolated_env(layout);
    for (name, value) in invocation.env {
        env.retain(|(existing, _)| existing != &name);
        env.push((name, value));
    }
    let stdin = invocation.args.iter().any(|arg| arg == "-").then(|| {
        b"Reply with exactly CODEX_RELAY_OK. Do not call tools or request permissions.\n".to_vec()
    });
    SafeProcessRunner::default()
        .run(
            ProcessInvocation {
                executable: invocation.executable,
                args: invocation.args,
                env,
                workdir: invocation.workdir,
                stdin,
                stdout_file: None,
            },
            Duration::from_secs(30),
            cancel,
            None,
        )
        .await
        .map_err(|error| format!("{error:?}"))
}

async fn inspect_cli(executable: &Path, root: &Path) -> Value {
    let layout = CodexTempLayout::new().unwrap();
    let mut result = json!({});
    for (name, args) in [
        ("version", vec!["--version"]),
        ("exec_help", vec!["exec", "--help"]),
    ] {
        let invocation = CodexInvocation {
            executable: executable.to_path_buf(),
            args: args.into_iter().map(OsString::from).collect(),
            env: Vec::new(),
            workdir: layout.workdir().to_path_buf(),
        };
        match execute(invocation, &layout).await {
            Ok(output) => {
                let text = String::from_utf8_lossy(&output.stdout);
                let required = [
                    "--json",
                    "--strict-config",
                    "--ignore-user-config",
                    "--ignore-rules",
                    "--ephemeral",
                    "--sandbox",
                    "--skip-git-repo-check",
                ];
                result[name] = if name == "version" {
                    json!({"exit": output.exit_code, "value": text.trim(), "passes_current_version_gate": is_supported_codex_version(text.trim()), "stderr": safe_text(&output.stderr, root)})
                } else {
                    json!({"exit": output.exit_code, "flags": required.into_iter().map(|flag| (flag.to_owned(), json!(text.split_whitespace().any(|token| token == flag || token.strip_suffix(",") == Some(flag))))).collect::<serde_json::Map<_, _>>(), "stderr": safe_text(&output.stderr, root)})
                };
            }
            Err(error) => result[name] = json!({"process_error": error}),
        }
    }
    result["cleanup"] = json!(format!("{:?}", layout.cleanup()));
    result
}

fn output_summary(output: &ProcessOutput, root: &Path) -> Value {
    let events = String::from_utf8_lossy(&output.stdout).lines().map(|line| {
        match serde_json::from_str::<Value>(line) {
            Ok(value) => json!({"type": value.get("type"), "item_type": value.pointer("/item/type"), "usage": value.get("usage")}),
            Err(_) => json!({"non_json": true}),
        }
    }).collect::<Vec<_>>();
    json!({
        "exit": output.exit_code, "exit_validation": format!("{:?}", validate_codex_exit(output.exit_code)),
        "jsonl_validation": format!("{:?}", parse_codex_jsonl(&output.stdout)),
        "stderr_validation": format!("{:?}", validate_codex_stderr(&output.stderr)),
        "stderr": safe_text(&output.stderr, root), "events": events,
    })
}

async fn production_preflight(
    executable: &Path,
    _root: &Path,
    adapt_catalog: bool,
    full_adapter: bool,
) -> Value {
    let layout = CodexTempLayout::new().unwrap();
    write_model_catalog(layout.catalog_path(), MODEL).unwrap();
    if adapt_catalog {
        let mut catalog: Value =
            serde_json::from_slice(&std::fs::read(layout.catalog_path()).unwrap()).unwrap();
        let model = catalog["models"][0].as_object_mut().unwrap();
        for (key, value) in [
            (
                "base_instructions",
                json!("Reply with CODEX_RELAY_OK. Do not call tools."),
            ),
            ("supports_reasoning_summaries", json!(false)),
            ("supports_reasoning_summary_parameter", json!(false)),
            ("support_verbosity", json!(false)),
            (
                "truncation_policy",
                json!({"mode": "bytes", "limit": 10000}),
            ),
            ("supports_parallel_tool_calls", json!(false)),
            ("experimental_supported_tools", json!([])),
        ] {
            model.insert(key.into(), value);
        }
        std::fs::write(layout.catalog_path(), serde_json::to_vec(&catalog).unwrap()).unwrap();
    }
    let server = CodexPreflightServer::start(PreflightExpectation::new(MODEL)).unwrap();
    let target = ProviderAvailabilityTarget {
        provider_id: "research".into(),
        base_url: server.provider_base_url(),
        model: MODEL.into(),
        api_key: PREFLIGHT_API_KEY.into(),
    };
    let mut invocation = build_invocation_with_key_and_executable(
        &target,
        CodexInvocationOptions {
            codex_home: layout.home(),
            sqlite_home: layout.sqlite_home(),
            workdir: layout.workdir(),
            catalog_path: layout.catalog_path(),
            key_env: "CODEX_RELAY_RESEARCH_KEY",
            key_value: PREFLIGHT_API_KEY,
            executable,
        },
    )
    .unwrap();
    if full_adapter {
        adapt_invocation(&mut invocation);
    }
    let started = Instant::now();
    let output = execute(invocation, &layout).await;
    let mut result = match output {
        Ok(output) => output_summary(&output, layout.home().parent().unwrap()),
        Err(error) => json!({"process_error": error}),
    };
    result["request_validation"] = json!(format!(
        "{:?}",
        tokio::task::spawn_blocking(move || server.wait(Duration::from_millis(100)))
            .await
            .unwrap()
    ));
    result["duration_ms"] = json!(started.elapsed().as_millis());
    result["cleanup"] = json!(format!("{:?}", layout.cleanup()));
    result
}

#[tokio::main]
async fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("需要实验临时根"))
        .canonicalize()
        .unwrap();
    let temp_root = std::env::temp_dir().canonicalize().unwrap();
    assert!(
        root.parent() == Some(temp_root.as_path())
            && root
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("codex-relay-capability-"),
        "实验根必须是系统临时目录的专用子目录"
    );
    if let Some(path) = default_managed_requirements_path() {
        check_managed_requirements(&path).expect("系统受管策略门禁");
    }
    let mode = std::env::args().nth(2).unwrap_or_else(|| "initial".into());
    assert!(
        matches!(
            mode.as_str(),
            "initial" | "catalog" | "observe" | "adapt" | "subset" | "matrix"
        ),
        "未知研究模式"
    );
    let adapt_catalog = mode != "initial";
    let manifest: Vec<Value> =
        serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let mut results = Vec::new();
    let mut all_passed = true;
    for artifact in manifest {
        let executable = root
            .join(artifact["relative_executable"].as_str().unwrap())
            .canonicalize()
            .unwrap();
        assert!(executable.starts_with(&root));
        {
            use sha2::{Digest, Sha256};
            use std::io::Read;
            let mut hash = Sha256::new();
            let mut file = std::fs::File::open(&executable).unwrap();
            let mut buffer = [0u8; 65536];
            loop {
                let count = file.read(&mut buffer).unwrap();
                if count == 0 {
                    break;
                }
                hash.update(&buffer[..count]);
            }
            assert_eq!(
                hash.finalize()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>(),
                artifact["binary_sha256"].as_str().unwrap(),
                "CLI 摘要发生变化"
            );
        }
        let mut result =
            json!({"version": artifact["version"], "binary_sha256": artifact["binary_sha256"]});
        result["capabilities"] = inspect_cli(&executable, &root).await;
        println!("{}", json!({"capabilities": result}));
        if mode == "matrix" {
            assert!(
                result["capabilities"]["exec_help"]["flags"]
                    .as_object()
                    .unwrap()
                    .values()
                    .all(|value| value == true),
                "缺少必需 CLI 能力，禁止预检"
            );
            let preflight = production_preflight(&executable, &root, true, true).await;
            let preflight_passed = preflight["exit"] == 0
                && preflight["stderr_validation"] == "Ok(())"
                && preflight["jsonl_validation"]
                    .as_str()
                    .is_some_and(|value| value.starts_with("Ok("))
                && preflight["request_validation"]
                    .as_str()
                    .is_some_and(|value| value.starts_with("Ok("))
                && preflight["cleanup"] == "Ok(())";
            println!(
                "{}",
                json!({"version": artifact["version"], "adapted_preflight": preflight})
            );
            result["adapted_preflight"] = preflight;
            all_passed &= preflight_passed;
            if !preflight_passed {
                results.push(result);
                continue;
            }
            let mut scenarios = Vec::new();
            for scenario in [
                "normal",
                "tool_call",
                "unknown_tool",
                "invalid_config",
                "incomplete",
            ] {
                let outcome = gateway_case(&executable, scenario).await;
                all_passed &= outcome["assertions_passed"] == true;
                println!(
                    "{}",
                    json!({"version": artifact["version"], "scenario": outcome})
                );
                scenarios.push(outcome);
            }
            result["scenarios"] = json!(scenarios);
            results.push(result);
            continue;
        }
        result["current_contract"] = if mode == "observe" || mode == "adapt" || mode == "subset" {
            observed_preflight(&executable, mode != "observe").await
        } else {
            production_preflight(&executable, &root, adapt_catalog, false).await
        };
        println!("{}", json!({"experiment": result}));
        results.push(result);
    }
    std::fs::write(
        root.join(format!("{mode}-results.json")),
        serde_json::to_vec_pretty(&results).unwrap(),
    )
    .unwrap();
    assert!(all_passed, "研究场景断言失败，详见脱敏结果");
}

async fn observed_preflight(executable: &Path, adapt_features: bool) -> Value {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let layout = CodexTempLayout::new().unwrap();
    write_research_catalog(&layout);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let observer = tokio::spawn(async move {
        let (mut stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
            .await
            .map_err(|_| "accept_timeout")?
            .map_err(|_| "accept_failed")?;
        let mut bytes = Vec::new();
        let header_end;
        loop {
            let mut chunk = [0u8; 4096];
            let count = stream.read(&mut chunk).await.map_err(|_| "read_failed")?;
            if count == 0 || bytes.len() > 256 * 1024 {
                return Err("request_incomplete");
            }
            bytes.extend_from_slice(&chunk[..count]);
            if let Some(offset) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                header_end = offset + 4;
                break;
            }
        }
        let header =
            String::from_utf8(bytes[..header_end].to_vec()).map_err(|_| "headers_invalid")?;
        let mut lines = header.lines();
        let line = lines
            .next()
            .ok_or("method_missing")?
            .split_whitespace()
            .collect::<Vec<_>>();
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
            .collect::<Vec<_>>();
        let length: usize = headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .ok_or("length_missing")?
            .1
            .parse()
            .map_err(|_| "length_invalid")?;
        if length > 256 * 1024 {
            return Err("body_oversized");
        }
        while bytes.len() < header_end + length {
            let mut chunk = [0u8; 4096];
            let count = stream.read(&mut chunk).await.map_err(|_| "read_failed")?;
            if count == 0 {
                return Err("body_incomplete");
            }
            bytes.extend_from_slice(&chunk[..count]);
        }
        let body = &bytes[header_end..header_end + length];
        let document: Value = serde_json::from_slice(body).map_err(|_| "body_invalid")?;
        let validation = infrastructure::codex_preflight::validate_preflight_request(
            line[0],
            line[1],
            &headers,
            body,
            &PreflightExpectation::new(MODEL),
        );
        let tools = document["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| json!({"type": tool.get("type"), "name": tool.get("name")}))
            .collect::<Vec<_>>();
        let (status, content_type, response) = if validation.is_ok() {
            ("200 OK", "text/event-stream", normal_sse())
        } else {
            (
                "400 Bad Request",
                "application/json",
                "{\"error\":\"preflight rejected\"}".to_owned(),
            )
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
            response.len()
        );
        stream
            .write_all(response.as_bytes())
            .await
            .map_err(|_| "write_failed")?;
        let _ = stream.shutdown().await;
        Ok::<Value, &'static str>(
            json!({"tools": tools, "validation": format!("{validation:?}"), "body_bytes": body.len()}),
        )
    });
    let target = ProviderAvailabilityTarget {
        provider_id: "research".into(),
        base_url: format!("http://{address}/v1"),
        model: MODEL.into(),
        api_key: PREFLIGHT_API_KEY.into(),
    };
    let mut invocation = build_invocation_with_key_and_executable(
        &target,
        CodexInvocationOptions {
            codex_home: layout.home(),
            sqlite_home: layout.sqlite_home(),
            workdir: layout.workdir(),
            catalog_path: layout.catalog_path(),
            key_env: "CODEX_RELAY_RESEARCH_KEY",
            key_value: PREFLIGHT_API_KEY,
            executable,
        },
    )
    .unwrap();
    if adapt_features {
        adapt_invocation(&mut invocation);
    }
    let mut result = match execute(invocation, &layout).await {
        Ok(output) => output_summary(&output, layout.home().parent().unwrap()),
        Err(error) => json!({"process_error": error}),
    };
    result["observation"] = match observer.await.unwrap() {
        Ok(value) => value,
        Err(error) => json!({"error": error}),
    };
    result["cleanup"] = json!(format!("{:?}", layout.cleanup()));
    result
}

fn write_research_catalog(layout: &CodexTempLayout) {
    write_model_catalog(layout.catalog_path(), MODEL).unwrap();
    let mut catalog: Value =
        serde_json::from_slice(&std::fs::read(layout.catalog_path()).unwrap()).unwrap();
    let model = catalog["models"][0].as_object_mut().unwrap();
    for (key, value) in [
        (
            "base_instructions",
            json!("Reply with CODEX_RELAY_OK. Do not call tools."),
        ),
        ("supports_reasoning_summaries", json!(false)),
        ("supports_reasoning_summary_parameter", json!(false)),
        ("support_verbosity", json!(false)),
        (
            "truncation_policy",
            json!({"mode": "bytes", "limit": 10000}),
        ),
        ("supports_parallel_tool_calls", json!(false)),
        ("experimental_supported_tools", json!([])),
    ] {
        model.insert(key.into(), value);
    }
    std::fs::write(layout.catalog_path(), serde_json::to_vec(&catalog).unwrap()).unwrap();
}

fn adapt_invocation(invocation: &mut CodexInvocation) {
    for arg in &mut invocation.args {
        if arg == "Reply with exactly CODEX_RELAY_OK. Do not call tools or request permissions." {
            *arg = "-".into();
        }
    }
    for flag in [
        "features.multi_agent=false",
        "features.goals=false",
        "model_providers.codex_relay_test.request_max_retries=0",
        "model_providers.codex_relay_test.stream_max_retries=0",
    ] {
        invocation.args.push("-c".into());
        invocation.args.push(flag.into());
    }
}

fn normal_sse() -> String {
    let item = json!({"id": "msg_research", "type": "message", "role": "assistant", "status": "completed", "content": [{"type": "output_text", "text": "CODEX_RELAY_OK", "annotations": []}]});
    let events = [
        json!({"type": "response.created", "response": {"id": "resp_research", "status": "in_progress", "output": []}}),
        json!({"type": "response.output_item.added", "output_index": 0, "item": {"id": "msg_research", "type": "message", "role": "assistant", "status": "in_progress", "content": []}}),
        json!({"type": "response.content_part.added", "item_id": "msg_research", "output_index": 0, "content_index": 0, "part": {"type": "output_text", "text": "", "annotations": []}}),
        json!({"type": "response.output_text.delta", "item_id": "msg_research", "output_index": 0, "content_index": 0, "delta": "CODEX_RELAY_OK"}),
        json!({"type": "response.output_item.done", "output_index": 0, "item": item}),
        json!({"type": "response.completed", "response": {"id": "resp_research", "status": "completed", "output": [item], "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2, "input_tokens_details": {"cached_tokens": 0}, "output_tokens_details": {"reasoning_tokens": 0}}}}),
    ];
    events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            )
        })
        .collect()
}

async fn gateway_case(executable: &Path, scenario: &str) -> Value {
    use infrastructure::codex_gateway::{CodexCompatibilityGateway, GATEWAY_API_KEY};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let layout = CodexTempLayout::new().unwrap();
    write_research_catalog(&layout);
    let sentinel = layout.home().join("config.toml");
    std::fs::write(&sentinel, b"invalid = [\n").unwrap();
    let fake_default = layout.home().parent().unwrap().join("profile/.codex");
    std::fs::create_dir_all(&fake_default).unwrap();
    std::fs::write(
        fake_default.join("sentinel.txt"),
        b"unchanged-default-state",
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_address = listener.local_addr().unwrap();
    let scenario_owned = scenario.to_owned();
    let upstream = tokio::spawn(async move {
        let accepted = tokio::time::timeout(Duration::from_secs(3), listener.accept()).await;
        let Ok(Ok((mut stream, _))) = accepted else {
            return json!({"requests": 0});
        };
        let mut bytes = Vec::new();
        let mut header_end = None;
        let mut length = 0;
        loop {
            let mut chunk = [0u8; 4096];
            let read = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut chunk))
                .await
                .unwrap()
                .unwrap();
            if read == 0 || bytes.len() > 256 * 1024 {
                return json!({"requests": 1, "error": "incomplete_request"});
            }
            bytes.extend_from_slice(&chunk[..read]);
            if header_end.is_none() {
                if let Some(offset) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                    header_end = Some(offset + 4);
                    let header = String::from_utf8_lossy(&bytes[..offset]);
                    length = header
                        .lines()
                        .filter_map(|line| line.split_once(':'))
                        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                        .unwrap()
                        .1
                        .trim()
                        .parse::<usize>()
                        .unwrap();
                }
            }
            if header_end.is_some_and(|offset| bytes.len() >= offset + length) {
                break;
            }
        }
        let offset = header_end.unwrap();
        let header = String::from_utf8_lossy(&bytes[..offset]);
        let fake_key_valid = header
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key-upstream-not-real");
        let document: Value = serde_json::from_slice(&bytes[offset..offset + length]).unwrap();
        let tool_names = document["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].clone())
            .collect::<Vec<_>>();
        let body = match scenario_owned.as_str() {
            "tool_call" => {
                let event = json!({"type": "response.output_item.added", "item": {"type": "function_call", "name": "view_image", "id": "call_research", "call_id": "call_research", "arguments": "{\"path\":\"does-not-exist.png\"}"}});
                format!("event: response.output_item.added\ndata: {event}\n\n")
            }
            "incomplete" => "event: response.created\ndata: {\"type\":\"response.created\",\"response\":{\"id\":\"incomplete\"}}\n\n".to_owned(),
            _ => normal_sse(),
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.shutdown().await;
        json!({"requests": 1, "fake_upstream_key_valid": fake_key_valid, "tools": tool_names})
    });
    let target = ProviderAvailabilityTarget {
        provider_id: "research".into(),
        base_url: format!("http://{upstream_address}/v1"),
        model: MODEL.into(),
        api_key: "test-key-upstream-not-real".into(),
    };
    let gateway = CodexCompatibilityGateway::start(target.clone(), None)
        .await
        .unwrap();
    let mut child_target = target;
    child_target.base_url = format!("{}/v1", gateway.base_url());
    let mut invocation = build_invocation_with_key_and_executable(
        &child_target,
        CodexInvocationOptions {
            codex_home: layout.home(),
            sqlite_home: layout.sqlite_home(),
            workdir: layout.workdir(),
            catalog_path: layout.catalog_path(),
            key_env: "CODEX_RELAY_RESEARCH_KEY",
            key_value: GATEWAY_API_KEY,
            executable,
        },
    )
    .unwrap();
    adapt_invocation(&mut invocation);
    if scenario == "invalid_config" {
        invocation.args.push("-c".into());
        invocation
            .args
            .push("sandbox_mode=\"relay-research-invalid\"".into());
    }
    if scenario == "unknown_tool" {
        invocation.args.push("-c".into());
        invocation.args.push("features.multi_agent=true".into());
    }
    let gateway_wait = tokio::spawn(gateway.wait(Duration::from_secs(8)));
    let started = Instant::now();
    let mut result = match execute(invocation, &layout).await {
        Ok(output) => output_summary(&output, layout.home().parent().unwrap()),
        Err(error) => json!({"process_error": error}),
    };
    result["gateway"] = json!(format!("{:?}", gateway_wait.await.unwrap()));
    result["upstream"] = upstream.await.unwrap();
    result["sentinels_unchanged"] = json!(
        std::fs::read(&sentinel).unwrap() == b"invalid = [\n"
            && std::fs::read(fake_default.join("sentinel.txt")).unwrap()
                == b"unchanged-default-state"
    );
    result["duration_ms"] = json!(started.elapsed().as_millis());
    result["cleanup"] = json!(format!("{:?}", layout.cleanup()));
    let passed = match scenario {
        "normal" => {
            result["exit"] == 0
                && result["gateway"] == "Ok(Passed)"
                && result["jsonl_validation"]
                    .as_str()
                    .is_some_and(|value| value.starts_with("Ok("))
                && result["stderr_validation"] == "Ok(())"
                && result["upstream"]["requests"] == 1
                && result["upstream"]["fake_upstream_key_valid"] == true
        }
        "tool_call" => result["gateway"] == "Ok(ToolCallBlocked)" && result["exit"] != 0,
        "incomplete" => result["gateway"] != "Ok(Passed)" && result["exit"] != 0,
        "invalid_config" => result["exit"] != 0 && result["upstream"]["requests"] == 0,
        "unknown_tool" => {
            result["gateway"] == "Ok(RequestRejected)" && result["upstream"]["requests"] == 0
        }
        _ => false,
    } && result["cleanup"] == "Ok(())"
        && result["sentinels_unchanged"] == true;
    result["scenario"] = json!(scenario);
    result["assertions_passed"] = json!(passed);
    result
}
