//! 仅显式指定 CLI 可执行文件时运行的隔离契约，不探测真实用户配置。
use super::codex_preflight::{CodexPreflightServer, PreflightExpectation};
use super::codex_process::{CodexProcessBackend, SystemCodexProcessBackend};
use super::codex_runner::*;
use crate::models::provider_availability::ProviderAvailabilityTarget;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

#[tokio::test]
#[ignore = "需显式指定 CODEX_RELAY_PROFILE_CONTRACT_EXE，仅访问临时 Home 和本地 Mock"]
async fn real_cli_profile_reads_updated_bearer_without_changing_terminal_environment() {
    let executable = PathBuf::from(
        std::env::var_os("CODEX_RELAY_PROFILE_CONTRACT_EXE")
            .expect("contract executable must be explicitly selected"),
    );
    assert!(executable.is_absolute() && executable.is_file());
    assert!(!executable.components().any(|part| {
        part.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(".codex")
    }));
    if let Some(path) = default_managed_requirements_path() {
        check_managed_requirements(&path).unwrap();
    }
    let layout = CodexTempLayout::new().unwrap();
    let root = layout.root().to_owned();
    let result = run_contract(&layout, &executable).await;
    layout
        .cleanup()
        .expect("isolated contract directory cleanup must be verified");
    assert!(!root.exists());
    result.expect(
        "isolated CLI profile contract failed; raw process output is intentionally omitted",
    );
}

async fn run_contract(
    layout: &CodexTempLayout,
    executable: &std::path::Path,
) -> Result<(), String> {
    let backend = SystemCodexProcessBackend::default();
    let (_sender, cancel) = tokio::sync::watch::channel(false);
    let probe = backend
        .run(
            layout.probe_invocation(executable, &["--version"]),
            Duration::from_secs(15),
            cancel.clone(),
        )
        .await
        .map_err(|_| "version process failed")?;
    if probe.exit_code != Some(0) {
        return Err("version probe rejected".into());
    }
    let version = parse_codex_version(&probe.stdout).map_err(|_| "version response invalid")?;
    eprintln!("isolated profile contract CLI version: {version}");
    let help = backend
        .run(
            layout.probe_invocation(executable, &["exec", "--help"]),
            Duration::from_secs(15),
            cancel.clone(),
        )
        .await
        .map_err(|_| "capability process failed")?;
    check_codex_capabilities(&help.stdout)
        .map_err(|error| format!("capability gate: {error:?}"))?;
    if !String::from_utf8_lossy(&help.stdout).contains("--profile") {
        return Err("profile capability absent".into());
    }
    let model = "gpt-5.6-sol";
    write_model_catalog(layout.catalog_path(), model).map_err(|_| "temporary catalog failed")?;
    std::fs::write(layout.home().join("config.toml"), "# isolated user base\n")
        .map_err(|_| "temporary base failed")?;
    let mut first_environment = None;
    for key in [
        "test-key-profile-first-not-real",
        "test-key-profile-second-not-real",
    ] {
        let server =
            CodexPreflightServer::start(PreflightExpectation::new(model).with_api_key(key))
                .map_err(|_| "mock startup failed")?;
        let target = ProviderAvailabilityTarget {
            provider_id: "codex_relay_test".into(),
            base_url: server.provider_base_url(),
            model: model.into(),
            api_key: key.into(),
        };
        let mut invocation = build_invocation_with_key_and_executable(
            &target,
            CodexInvocationOptions {
                executable,
                codex_home: layout.home(),
                sqlite_home: layout.sqlite_home(),
                workdir: layout.workdir(),
                catalog_path: layout.catalog_path(),
                key_env: "UNUSED_PROFILE_CONTRACT_API_KEY",
                key_value: "test-key-unused-not-real",
            },
        )?;
        // 本实验必须读临时 Profile，因此移除忽略用户配置选项和独立测试的 env 覆盖。
        let mut args = Vec::new();
        let mut original = invocation.args.into_iter();
        while let Some(arg) = original.next() {
            if arg == "--ignore-user-config" {
                continue;
            }
            if arg == "-c" {
                let value = original.next().ok_or("invalid invocation option")?;
                if value
                    .to_string_lossy()
                    .starts_with("model_providers.codex_relay_test.env_key=")
                {
                    continue;
                }
                args.extend([arg, value]);
            } else {
                args.push(arg);
            }
        }
        args.splice(
            1..1,
            [
                OsString::from("--profile"),
                OsString::from("relay-contract"),
            ],
        );
        invocation.args = args;
        if let Some(previous) = &first_environment {
            assert_eq!(&invocation.env, previous);
        } else {
            first_environment = Some(invocation.env.clone());
        }
        let config = format!(
            "[model_providers.codex_relay_test]\nname = 'Isolated profile contract'\nexperimental_bearer_token = '{key}'\n"
        );
        std::fs::write(layout.home().join("relay-contract.config.toml"), config)
            .map_err(|_| "temporary profile failed")?;
        let output = backend
            .run(invocation, Duration::from_secs(30), cancel.clone())
            .await
            .map_err(|_| "isolated turn failed")?;
        let observed = server.wait_cancellable(Duration::from_secs(3), cancel.clone());
        if observed.is_err() || output.exit_code != Some(0) {
            let stderr = super::safe_log::redact(&String::from_utf8_lossy(&output.stderr))
                .replace(&layout.root().display().to_string(), "<isolated-root>");
            let summary = stderr.chars().take(3000).collect::<String>();
            return Err(format!(
                "loopback={observed:?}; exit={:?}; stderr={summary}",
                output.exit_code
            ));
        }
        super::codex_jsonl::parse_codex_jsonl(&output.stdout)
            .map_err(|_| "CLI output contract failed")?;
        assert!(!String::from_utf8_lossy(&output.stdout).contains("test-key-"));
        assert!(!String::from_utf8_lossy(&output.stderr).contains("test-key-"));
    }
    Ok(())
}
