pub mod backup_commands;
pub mod cli_profile_commands;
pub mod connection_commands;
pub mod provider_availability_commands;
pub mod provider_commands;
pub mod self_check_commands;
pub mod settings_commands;

use crate::error::{AppError, CommandResult};
use serde::Serialize;

pub(crate) fn command_result<T>(result: Result<T, AppError>) -> CommandResult<T>
where
    T: Serialize,
{
    match result {
        Ok(data) => CommandResult::success(data),
        Err(error) => CommandResult::failure(&error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::AppState;
    use crate::error::AppError;
    use crate::infrastructure::path_service::AppPaths;
    use crate::models::backup::BackupFileName;
    use crate::models::health::HealthLevel;
    use crate::models::provider::{
        CreateProviderInput, ReorderProvidersInput, UpdateProviderFastInput,
    };
    use crate::models::settings::Settings;
    use crate::services::autostart_service::{AutostartBackend, AutostartService};
    use crate::services::self_check_service::{CodexCommandProbe, CodexProbeResult};
    use std::fs;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FakeAutostartBackend {
        enabled: Mutex<bool>,
    }

    impl AutostartBackend for FakeAutostartBackend {
        fn is_enabled(&self) -> Result<bool, AppError> {
            Ok(*self.enabled.lock().unwrap())
        }

        fn enable(&self) -> Result<(), AppError> {
            *self.enabled.lock().unwrap() = true;
            Ok(())
        }

        fn disable(&self) -> Result<(), AppError> {
            *self.enabled.lock().unwrap() = false;
            Ok(())
        }
    }

    struct FakeCodexProbe;

    impl CodexCommandProbe for FakeCodexProbe {
        fn probe(
            &self,
            _timeout: std::time::Duration,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = CodexProbeResult> + Send + '_>>
        {
            Box::pin(async { CodexProbeResult::Detected("codex-cli 1.0.0".into()) })
        }
    }

    fn create_state() -> (tempfile::TempDir, AppState) {
        let directory = tempfile::tempdir().unwrap();
        let paths = AppPaths::for_test(
            directory.path().join("codex"),
            directory.path().join("app-data"),
        )
        .unwrap();
        fs::create_dir_all(&paths.codex_home).unwrap();
        fs::create_dir_all(&paths.app_data_dir).unwrap();
        fs::write(
            &paths.config_file,
            include_str!("../../../fixtures/config-multiple-providers.toml"),
        )
        .unwrap();
        fs::write(
            &paths.auth_file,
            include_str!("../../../fixtures/auth-api-key.json"),
        )
        .unwrap();
        fs::write(
            &paths.providers_file,
            include_str!("../../../fixtures/providers-multiple.json"),
        )
        .unwrap();
        fs::write(
            &paths.provider_preferences_file,
            include_str!("../../../fixtures/provider-preferences-multiple.json"),
        )
        .unwrap();
        let autostart = AutostartService::new(Arc::new(FakeAutostartBackend::default()));
        let state = AppState::new(paths, "0.1.0", autostart, Arc::new(FakeCodexProbe)).unwrap();
        (directory, state)
    }

    #[test]
    fn provider_list_command_uses_uniform_result_without_secrets() {
        let (_directory, state) = create_state();

        let result = provider_commands::list_providers_inner(&state);
        let json = serde_json::to_string(&result).unwrap();

        assert!(result.success);
        assert!(result.error.is_none());
        assert!(!json.contains("test-key-a-not-real"));
        assert!(!json.contains("test-key-b-not-real"));
        assert!(!json.contains("\"apiKey\":"));
    }

    #[test]
    fn cli_profile_commands_list_without_exposing_or_touching_user_environment_in_tests() {
        let (_directory, state) = create_state();
        let profile = state.paths.codex_home.join("fixture.config.toml");
        let config = r#"
model_provider = "fixture_vendor"
[model_providers.fixture_vendor]
name = "Fixture"
base_url = "https://fixture.example.test/v1"
env_key = "FIXTURE_VENDOR_TOKEN"
"#;
        fs::write(&profile, config).unwrap();

        let result = cli_profile_commands::list_cli_profiles_inner(&state);
        let json = serde_json::to_value(result).unwrap();
        let item = &json["data"]["profiles"][0];
        assert_eq!(item["command"], "codex -p fixture");
        assert_eq!(item["variable"], "FIXTURE_VENDOR_TOKEN");
        assert_eq!(item["keyStatus"]["restriction"], "environmentUnavailable");
        assert_eq!(item["keyStatus"]["user"], "unavailable");
        assert_eq!(item["keyStatus"]["relayProcess"], "unavailable");
        let denied = cli_profile_commands::prepare_profile_key_edit_inner(&state, "fixture");
        assert_eq!(denied.error.unwrap().code, "PROFILE_KEY_READ_ONLY");
        assert_eq!(fs::read_to_string(profile).unwrap(), config);
        assert!(
            !state
                .paths
                .app_data_dir
                .join("profile-env-pending")
                .exists()
        );
    }

    #[tokio::test]
    async fn cli_model_options_command_persists_without_exposing_or_mutating_secrets() {
        let (_directory, state) = create_state();
        let profile = state.paths.codex_home.join("manual.config.toml");
        let config = "model_provider = 'provider-a'\n[model_providers.provider-a]\nbase_url = 'https://provider-a.example.test/v1'\nenv_key = 'OPENAI_API_KEY'\n";
        fs::write(&profile, config).unwrap();
        let result = connection_commands::update_cli_profile_model_options_inner(
            &state,
            crate::models::connection::UpdateCliProfileModelOptionsInput {
                profile_name: "manual".into(),
                model_id: "manual-model".into(),
                action: crate::models::connection::CliModelOptionsAction::Add,
                expected_files: state
                    .provider_service
                    .connection_service()
                    .list()
                    .unwrap()
                    .fingerprints,
            },
        )
        .await;
        assert!(result.success);
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("manual-model"));
        assert!(!json.contains("test-key-a-not-real"));
        assert_eq!(fs::read_to_string(profile).unwrap(), config);
    }

    #[tokio::test]
    async fn cli_model_fetch_command_requires_binding_without_leaking_profile_credentials() {
        let (_directory, state) = create_state();
        let profile = state.paths.codex_home.join("manual.config.toml");
        let config = "model_provider = 'provider-a'\n[model_providers.provider-a]\nbase_url = 'https://provider-a.example.test/v1'\nexperimental_bearer_token = 'test-key-cli-fetch-not-real'\n";
        fs::write(&profile, config).unwrap();
        let result = connection_commands::fetch_cli_profile_models_inner(
            &state,
            crate::models::connection::FetchCliProfileModelsInput {
                profile_name: "manual".into(),
                use_proxy: false,
                expected_files: state
                    .provider_service
                    .connection_service()
                    .list()
                    .unwrap()
                    .fingerprints,
            },
        )
        .await;
        assert!(!result.success);
        assert_eq!(
            result.error.as_ref().unwrap().code,
            "PROFILE_CONNECTION_REQUIRED"
        );
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("test-key-cli-fetch-not-real"));
        assert_eq!(fs::read_to_string(profile).unwrap(), config);
    }

    #[tokio::test]
    async fn reorder_provider_command_returns_safe_success_and_order() {
        let (_directory, state) = create_state();
        let current = state.provider_service.list_providers().unwrap();
        let result = provider_commands::reorder_providers_inner(
            &state,
            ReorderProvidersInput {
                provider_ids: vec!["provider-b".into(), "provider-a".into()],
                expected_files: current.fingerprints,
            },
        )
        .await;

        assert!(result.success);
        let ids = result
            .data
            .unwrap()
            .providers
            .into_iter()
            .map(|provider| provider.id)
            .collect::<Vec<_>>();
        assert_eq!(ids, ["provider-b", "provider-a"]);
    }

    #[tokio::test]
    async fn reorder_cli_profiles_command_returns_safe_success_and_persists_order() {
        let (_directory, state) = create_state();
        for name in ["alpha", "beta"] {
            fs::write(
                state.paths.codex_home.join(format!("{name}.config.toml")),
                "model_provider = \"provider-a\"\n[model_providers.provider-a]\nbase_url = \"https://provider-a.example.test/v1\"\nexperimental_bearer_token = \"test-key-cli-order-not-real\"\n",
            )
            .unwrap();
        }
        let current = state.cli_profile_service.list().unwrap();
        let result = cli_profile_commands::reorder_cli_profiles_inner(
            &state,
            crate::models::cli_profile::ReorderCliProfilesInput {
                profile_names: Some(vec!["beta".into(), "alpha".into()]),
                group_order: Some(vec!["unlinked".into()]),
                expected_files: current.fingerprints,
            },
        )
        .await;

        assert!(result.success);
        let data = result.data.unwrap();
        let names = data
            .profiles
            .iter()
            .map(|profile| profile.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["beta", "alpha"]);
        assert_eq!(data.group_order, ["unlinked"]);
    }

    #[tokio::test]
    async fn update_provider_fast_command_returns_typed_success() {
        let (_directory, state) = create_state();
        let current = state.provider_service.list_providers().unwrap();

        let result = provider_commands::update_provider_fast_inner(
            &state,
            UpdateProviderFastInput {
                provider_id: "provider-a".into(),
                enabled: true,
                expected_files: current.fingerprints,
            },
        )
        .await;

        assert!(result.success);
        assert!(result.error.is_none());
        assert!(result.data.unwrap().providers[0].fast_enabled);
    }

    #[tokio::test]
    async fn invalid_create_command_returns_safe_code_without_stack() {
        let (_directory, state) = create_state();
        let current = state.provider_service.list_providers().unwrap();
        let input = CreateProviderInput {
            id: "invalid.id".into(),
            name: "Provider".into(),
            base_url_name: "主用地址".into(),
            base_url: "https://example.com/v1".into(),
            wire_api: "responses".into(),
            models: vec!["gpt-5.6-sol".into()],
            fast_enabled: false,
            api_key_name: "主用密钥".into(),
            api_key: "test-key-command-not-real".into(),
            activate_after_save: false,
            expected_files: current.fingerprints,
        };

        let result = provider_commands::create_provider_inner(&state, input).await;
        let json = serde_json::to_string(&result).unwrap();

        assert!(!result.success);
        assert_eq!(result.error.unwrap().code, "INVALID_PROVIDER_ID");
        assert!(!json.contains("test-key-command-not-real"));
        assert!(!json.to_lowercase().contains("backtrace"));
    }

    #[test]
    fn settings_command_reports_actual_autostart_state() {
        let (_directory, state) = create_state();

        let initial = settings_commands::get_settings_inner(&state);
        assert!(!initial.data.unwrap().autostart.actual_enabled);

        let enabled = settings_commands::set_autostart_inner(&state, true);
        let data = enabled.data.unwrap();
        assert!(data.settings.autostart_enabled);
        assert!(data.autostart.actual_enabled);
        assert!(data.autostart.is_consistent);
    }

    #[test]
    fn saving_preferences_preserves_latest_window_bounds() {
        let (_directory, state) = create_state();
        let latest_window = crate::models::settings::WindowBounds {
            width: 1100,
            height: 760,
            x: Some(120),
            y: Some(80),
        };
        state
            .settings_service
            .update(|settings| settings.window = latest_window.clone())
            .unwrap();
        let stale_form = Settings {
            close_to_tray: false,
            ..Settings::default()
        };

        state.save_settings(stale_form).unwrap();
        let saved = state.settings_service.load_or_create().unwrap();

        assert!(!saved.close_to_tray);
        assert_eq!(saved.window, latest_window);
    }

    #[test]
    fn critical_self_check_command_does_not_require_async_runtime() {
        let (_directory, state) = create_state();

        let result = self_check_commands::run_critical_self_check_inner(&state);

        assert!(result.success);
        assert_eq!(result.data.unwrap().level, HealthLevel::Normal);
    }

    #[test]
    fn exit_command_marks_the_explicit_exit_guard() {
        let (_directory, state) = create_state();

        settings_commands::request_exit_inner(&state);

        assert!(state.tray_runtime.exit_requested());
    }

    #[tokio::test]
    async fn backup_commands_list_transaction_backups_after_switch() {
        let (_directory, state) = create_state();
        provider_commands::switch_provider_inner(&state, "provider-b".into()).await;

        let backups = backup_commands::list_backups_inner(&state);

        assert!(backups.success);
        assert_eq!(backups.data.unwrap().backups.len(), 1);
    }

    #[test]
    fn cli_profile_open_command_rejects_traversal_and_missing_without_leaking_paths() {
        let (_directory, state) = create_state();

        let traversal =
            cli_profile_commands::open_cli_profile_file_inner(&state, "..\\outside".into());
        let traversal_json = serde_json::to_string(&traversal).unwrap();
        assert!(!traversal.success);
        assert_eq!(traversal.error.unwrap().code, "INVALID_CLI_PROFILE_NAME");
        assert!(!traversal_json.contains("outside"));
        assert!(!traversal_json.contains("CodexRelay"));

        let missing = cli_profile_commands::open_cli_profile_file_inner(&state, "absent".into());
        assert!(!missing.success);
        assert_eq!(missing.error.unwrap().code, "CLI_PROFILE_NOT_FOUND");
    }

    #[tokio::test]
    async fn cli_profile_apply_model_command_updates_profile_without_leaking_secrets() {
        let (_directory, state) = create_state();
        let profile = state.paths.codex_home.join("manual.config.toml");
        let config = "# keep comment\nmodel_provider = 'provider-a'\n[model_providers.provider-a]\nbase_url = 'https://provider-a.example.test/v1'\nexperimental_bearer_token = 'test-key-cli-apply-not-real'\n";
        fs::write(&profile, config).unwrap();

        let result = connection_commands::apply_cli_profile_model_inner(
            &state,
            crate::models::connection::ApplyCliProfileModelInput {
                profile_name: "manual".into(),
                model_id: "gpt-6.2-astra".into(),
                expected_files: state
                    .provider_service
                    .connection_service()
                    .list()
                    .unwrap()
                    .fingerprints,
            },
        )
        .await;
        assert!(result.success);
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("test-key-cli-apply-not-real"));
        assert!(!json.contains("test-key-a-not-real"));
        let saved = fs::read_to_string(&profile).unwrap();
        assert!(saved.contains("# keep comment"));
        assert!(saved.contains("model = \"gpt-6.2-astra\""));
        assert!(saved.contains("test-key-cli-apply-not-real"));

        let listed = cli_profile_commands::list_cli_profiles_inner(&state);
        assert!(listed.success);
        let item = listed
            .data
            .unwrap()
            .profiles
            .into_iter()
            .find(|item| item.name == "manual")
            .unwrap();
        assert_eq!(item.model.as_deref(), Some("gpt-6.2-astra"));
        assert_eq!(
            item.model_source,
            crate::models::cli_profile::ProfileModelSource::Profile
        );

        let effort_result = connection_commands::apply_cli_profile_reasoning_effort_inner(
            &state,
            crate::models::connection::ApplyCliProfileReasoningEffortInput {
                profile_name: "manual".into(),
                reasoning_effort: Some("high".into()),
                expected_files: result.data.unwrap().fingerprints,
            },
        )
        .await;
        assert!(effort_result.success);
        let effort_json = serde_json::to_string(&effort_result).unwrap();
        assert!(!effort_json.contains("test-key-cli-apply-not-real"));
        assert!(!effort_json.contains("test-key-a-not-real"));
        let saved_effort = fs::read_to_string(&profile).unwrap();
        assert!(saved_effort.contains("# keep comment"));
        assert!(saved_effort.contains("model = \"gpt-6.2-astra\""));
        assert!(saved_effort.contains("model_reasoning_effort = \"high\""));

        let listed_after_effort = cli_profile_commands::list_cli_profiles_inner(&state);
        assert!(listed_after_effort.success);
        let updated_item = listed_after_effort
            .data
            .unwrap()
            .profiles
            .into_iter()
            .find(|item| item.name == "manual")
            .unwrap();
        assert_eq!(updated_item.reasoning_effort.as_deref(), Some("high"));
        assert_eq!(
            updated_item.reasoning_effort_source,
            crate::models::cli_profile::ProfileModelSource::Profile
        );
        assert_eq!(
            updated_item.reasoning_effort_options,
            vec!["low", "medium", "high", "xhigh", "max", "ultra"]
        );
    }

    #[test]
    fn backup_open_command_rejects_traversal_without_exposing_a_path() {
        let (_directory, state) = create_state();

        let result = backup_commands::open_backup_file_inner(
            &state,
            "..\\outside".into(),
            BackupFileName::Metadata,
        );
        let json = serde_json::to_string(&result).unwrap();

        assert!(!result.success);
        assert_eq!(result.error.unwrap().code, "INVALID_BACKUP_NAME");
        assert!(!json.contains("outside"));
        assert!(!json.contains("CodexRelay"));
    }

    #[tokio::test]
    async fn provider_availability_commands_validate_request_ids_without_writing_files() {
        let (_directory, state) = create_state();
        let before_config = fs::read(&state.paths.config_file).unwrap();
        let before_auth = fs::read(&state.paths.auth_file).unwrap();

        let api = provider_availability_commands::test_provider_api_inner(
            &state,
            "provider-a".into(),
            "not-a-uuid".into(),
            false,
        )
        .await;
        let codex = provider_availability_commands::test_provider_codex_compatibility_inner(
            &state,
            "provider-a".into(),
            "not-a-uuid".into(),
            true,
        )
        .await;
        let cancel =
            provider_availability_commands::cancel_provider_test_inner(&state, "not-a-uuid".into());

        for result in [
            serde_json::to_string(&api).unwrap(),
            serde_json::to_string(&codex).unwrap(),
            serde_json::to_string(&cancel).unwrap(),
        ] {
            assert!(result.contains("INVALID_PROVIDER_TEST_REQUEST_ID"));
            assert!(!result.contains("test-key-a-not-real"));
            assert!(!result.contains("CodexRelay"));
        }
        assert_eq!(fs::read(&state.paths.config_file).unwrap(), before_config);
        assert_eq!(fs::read(&state.paths.auth_file).unwrap(), before_auth);
    }

    #[tokio::test]
    async fn application_write_syncs_baseline_without_hiding_external_edits_and_acknowledge_resets_it()
     {
        let (_directory, state) = create_state();
        let critical = self_check_commands::run_critical_self_check_inner(&state);
        assert!(critical.success);

        // Create a bound CLI profile and apply a model via the command.
        let profile = state.paths.codex_home.join("bound-cli.config.toml");
        let profile_toml = "model_provider = \"provider-a\"\n[model_providers.provider-a]\nbase_url = \"https://provider-a.example.com/v1\"\nexperimental_bearer_token = \"test-key-cli-sync-not-real\"\n";
        fs::write(&profile, profile_toml).unwrap();

        let applied = connection_commands::apply_cli_profile_model_inner(
            &state,
            crate::models::connection::ApplyCliProfileModelInput {
                profile_name: "bound-cli".into(),
                model_id: "gpt-6.2-astra".into(),
                expected_files: state
                    .provider_service
                    .connection_service()
                    .list()
                    .unwrap()
                    .fingerprints,
            },
        )
        .await;
        assert!(applied.success);

        // Extended self-check must NOT report external modification after Relay's own write.
        let report = self_check_commands::run_extended_self_check_inner(&state).await;
        assert!(report.success);
        let ext = report
            .data
            .unwrap()
            .checks
            .into_iter()
            .find(|check| check.id == "external-modification")
            .unwrap();
        assert_eq!(ext.level, HealthLevel::Normal);

        // External edit to config.toml followed by a Relay write that only touches preferences.
        let original_config = fs::read_to_string(&state.paths.config_file).unwrap();
        fs::write(
            &state.paths.config_file,
            format!("{original_config}\n# external comment\n"),
        )
        .unwrap();

        // A failed application write must not clear the external edit.
        let failed = connection_commands::apply_cli_profile_model_inner(
            &state,
            crate::models::connection::ApplyCliProfileModelInput {
                profile_name: "bound-cli".into(),
                model_id: "bad\nmodel".into(),
                expected_files: state
                    .provider_service
                    .connection_service()
                    .list()
                    .unwrap()
                    .fingerprints,
            },
        )
        .await;
        assert!(!failed.success);

        // A valid Relay write touching provider-preferences.json via update_cli_profile_model_options
        // must NOT report provider-preferences.json and must STILL report config.toml.
        let updated_options = connection_commands::update_cli_profile_model_options_inner(
            &state,
            crate::models::connection::UpdateCliProfileModelOptionsInput {
                profile_name: "bound-cli".into(),
                model_id: "gpt-6.2-astra".into(),
                action: crate::models::connection::CliModelOptionsAction::Add,
                expected_files: state
                    .provider_service
                    .connection_service()
                    .list()
                    .unwrap()
                    .fingerprints,
            },
        )
        .await;
        assert!(updated_options.success);

        let drifted = self_check_commands::run_extended_self_check_inner(&state).await;
        let drifted_ext = drifted
            .data
            .unwrap()
            .checks
            .into_iter()
            .find(|check| check.id == "external-modification")
            .unwrap();
        assert_eq!(drifted_ext.level, HealthLevel::Warning);
        assert!(
            drifted_ext
                .details
                .iter()
                .any(|item| item == "config.toml：内容已变更")
        );
        assert!(
            !drifted_ext
                .details
                .iter()
                .any(|item| item.contains("provider-preferences.json"))
        );

        // Explicit user acknowledgement clears the warning.
        let acknowledged = self_check_commands::acknowledge_self_check_baseline_inner(&state).await;
        assert!(acknowledged.success);
        let ack_ext = acknowledged
            .data
            .unwrap()
            .checks
            .into_iter()
            .find(|check| check.id == "external-modification")
            .unwrap();
        assert_eq!(ack_ext.level, HealthLevel::Normal);
    }
}
