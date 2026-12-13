use super::*;
use crate::infrastructure::user_environment::{UserEnvironmentTransaction, unavailable};
use crate::models::cli_profile::{KeyRestriction, VariablePresence};
use crate::services::backup_service::BackupService;
use crate::services::provider_secret_service::ProviderSecret;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

const PRIMARY_KEY_ID: &str = "11111111-1111-4111-8111-111111111111";
const BACKUP_KEY_ID: &str = "22222222-2222-4222-8222-222222222222";

#[derive(Default)]
struct FakeEnvironment {
    users: Mutex<BTreeMap<String, UserValue>>,
    machine: BTreeSet<String>,
    process: BTreeSet<String>,
    failure: Mutex<Option<SaveFault>>,
    fail_next_read: Mutex<bool>,
    during_stage: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    notified: Mutex<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveFault {
    Stage,
    Commit,
    ReadBack,
    CompetingWriter,
    Abort,
}

struct FakeTransaction<'store> {
    environment: &'store FakeEnvironment,
    staged: Option<(String, UserValue)>,
}

impl UserEnvironment for FakeEnvironment {
    fn user_value(&self, name: &str) -> Result<UserValue, AppError> {
        if name == "UNKNOWN_API_KEY" || std::mem::take(&mut *self.fail_next_read.lock().unwrap()) {
            return Err(unavailable());
        }
        Ok(self
            .users
            .lock()
            .unwrap()
            .get(&name.to_ascii_uppercase())
            .cloned()
            .unwrap_or(UserValue::Missing))
    }

    fn system_has_value(&self, name: &str) -> Result<bool, AppError> {
        Ok(self.machine.contains(&name.to_ascii_uppercase()))
    }

    fn process_has_value(&self, name: &str) -> Result<bool, AppError> {
        Ok(self.process.contains(&name.to_ascii_uppercase()))
    }

    fn begin(&self) -> Result<Box<dyn UserEnvironmentTransaction + '_>, AppError> {
        Ok(Box::new(FakeTransaction {
            environment: self,
            staged: None,
        }))
    }

    fn notify_changed(&self) -> bool {
        *self.notified.lock().unwrap() = true;
        true
    }
}

impl UserEnvironmentTransaction for FakeTransaction<'_> {
    fn read(&self, name: &str) -> Result<UserValue, AppError> {
        if let Some((target, staged)) = &self.staged
            && target.eq_ignore_ascii_case(name)
        {
            return Ok(staged.clone());
        }
        self.environment.user_value(name)
    }

    fn stage(&mut self, name: &str, value: &UserValue) -> Result<(), AppError> {
        self.staged = Some((name.to_ascii_uppercase(), value.clone()));
        if let Some(change) = self.environment.during_stage.lock().unwrap().take() {
            change();
        }
        if matches!(
            *self.environment.failure.lock().unwrap(),
            Some(SaveFault::Stage | SaveFault::Abort)
        ) {
            return Err(unavailable());
        }
        Ok(())
    }

    fn commit(self: Box<Self>) -> Result<(), AppError> {
        let fault = self.environment.failure.lock().unwrap().take();
        if fault == Some(SaveFault::Commit) {
            return Err(unavailable());
        }
        let (name, value) = self.staged.unwrap();
        let mut users = self.environment.users.lock().unwrap();
        if fault == Some(SaveFault::CompetingWriter) {
            users.insert(name, text("test-key-external-not-real"));
        } else if value == UserValue::Missing {
            users.remove(&name);
        } else {
            users.insert(name, value);
        }
        if fault == Some(SaveFault::ReadBack) {
            *self.environment.fail_next_read.lock().unwrap() = true;
        }
        Ok(())
    }

    fn roll_back(self: Box<Self>) -> Result<(), AppError> {
        if self.environment.failure.lock().unwrap().take() == Some(SaveFault::Abort) {
            return Err(unavailable());
        }
        Ok(())
    }
}

fn temporary_paths() -> (tempfile::TempDir, AppPaths) {
    let temporary = tempfile::tempdir().unwrap();
    let paths =
        AppPaths::for_test(temporary.path().join("home"), temporary.path().join("app")).unwrap();
    fs::create_dir(&paths.codex_home).unwrap();
    (temporary, paths)
}

fn write_profile(paths: &AppPaths, name: &str, variable: &str) {
    fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            format!("model_provider = 'vendor'\n[model_providers.vendor]\nbase_url = 'https://vendor.test'\nenv_key = '{variable}'\n"),
        ).unwrap();
}

fn service_at(paths: AppPaths, environment: Arc<FakeEnvironment>) -> CliProfileService {
    let backup = BackupService::new(paths.backups_dir.clone(), "0.0.0");
    CliProfileService::with_environment(TransactionService::new(paths, backup), environment)
}

fn text(value: &str) -> UserValue {
    UserValue::text(value)
}

fn provider_key_fixture() -> ProviderSecretStore {
    let mut store = ProviderSecretStore::default();
    store.providers.insert(
        "vendor".to_owned(),
        ProviderSecret::from_named_api_keys(
            vec![
                NamedApiKey {
                    id: PRIMARY_KEY_ID.to_owned(),
                    name: "主用".to_owned(),
                    api_key: "test-key-primary-not-real".to_owned(),
                },
                NamedApiKey {
                    id: BACKUP_KEY_ID.to_owned(),
                    name: "备用".to_owned(),
                    api_key: "test-key-backup-not-real".to_owned(),
                },
            ],
            PRIMARY_KEY_ID,
        )
        .unwrap(),
    );
    store.providers.insert(
        "other".to_owned(),
        ProviderSecret::single_named("其他", "test-key-other-provider-not-real").unwrap(),
    );
    store
}

fn write_default_provider_fixture(paths: &AppPaths) {
    let config = r#"model_provider = "other"
[model_providers.other]
name = "Shared name"
base_url = "https://other.test"
[model_providers.vendor]
name = "Shared name"
base_url = "https://vendor.test"
"#;
    fs::write(&paths.config_file, config).unwrap();
}

#[test]
fn model_projection_hides_tokens_and_user_keys_in_configured_model_names() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    let environment = Arc::new(FakeEnvironment::default());
    environment.users.lock().unwrap().insert(
        "MODEL_API_KEY".into(),
        UserValue::text("test-key-env-not-real"),
    );
    for (name, model, auth) in [
        (
            "bearer",
            "prefix-test-key-direct-not-real",
            "experimental_bearer_token = 'test-key-direct-not-real'",
        ),
        ("env", "test-key-env-not-real", "env_key = 'MODEL_API_KEY'"),
    ] {
        fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            format!(
                "model = '{model}'\nmodel_provider = 'vendor'\n[model_providers.vendor]\n{auth}\n"
            ),
        )
        .unwrap();
    }
    let list = service_at(paths, environment).list().unwrap();
    assert_eq!(list.profiles.len(), 2);
    for profile in list.profiles {
        assert!(profile.model.is_none());
        assert_eq!(
            profile.model_source,
            crate::models::cli_profile::ProfileModelSource::Unavailable
        );
    }
}

#[test]
fn reasoning_effort_projection_exposes_options_and_hides_profile_secrets() {
    let (_temporary, paths) = temporary_paths();
    let config = r#"
model = "gpt-6.3-astra"
model_reasoning_effort = "medium"
model_provider = "vendor"

[model_providers.vendor]
base_url = "https://vendor.example.test/v1"
env_key = "VENDOR_API_KEY"
"#;
    fs::write(&paths.config_file, config).unwrap();
    let environment = Arc::new(FakeEnvironment::default());
    environment.users.lock().unwrap().insert(
        "EFFORT_API_KEY".into(),
        UserValue::text("test-key-effort-env-not-real"),
    );
    fs::write(
        paths.codex_home.join("inherited.config.toml"),
        "model_provider = 'vendor'\n",
    )
    .unwrap();
    fs::write(
        paths.codex_home.join("explicit.config.toml"),
        "model = 'custom-model'\nmodel_reasoning_effort = 'xhigh'\nmodel_provider = 'vendor'\n",
    )
    .unwrap();
    fs::write(
        paths.codex_home.join("secret-effort.config.toml"),
        "model = 'gpt-6.3-astra'\nmodel_reasoning_effort = 'prefix-test-key-effort-env-not-real'\nmodel_provider = 'vendor'\n[model_providers.vendor]\nenv_key = 'EFFORT_API_KEY'\n",
    )
    .unwrap();

    let list = service_at(paths, environment).list().unwrap();
    let inherited = list
        .profiles
        .iter()
        .find(|item| item.name == "inherited")
        .unwrap();
    assert_eq!(inherited.reasoning_effort.as_deref(), Some("medium"));
    assert_eq!(
        inherited.reasoning_effort_source,
        crate::models::cli_profile::ProfileModelSource::Default
    );
    assert_eq!(
        inherited.reasoning_effort_options,
        vec!["low", "medium", "high", "xhigh", "max"]
    );

    let explicit = list
        .profiles
        .iter()
        .find(|item| item.name == "explicit")
        .unwrap();
    assert_eq!(explicit.reasoning_effort.as_deref(), Some("xhigh"));
    assert_eq!(
        explicit.reasoning_effort_source,
        crate::models::cli_profile::ProfileModelSource::Profile
    );
    assert!(
        explicit
            .reasoning_effort_options
            .contains(&"ultra".to_owned())
    );

    let secret = list
        .profiles
        .iter()
        .find(|item| item.name == "secret-effort")
        .unwrap();
    assert!(secret.reasoning_effort.is_none());
    assert_eq!(
        secret.reasoning_effort_source,
        crate::models::cli_profile::ProfileModelSource::Unavailable
    );
}

#[test]
fn lists_direct_bearer_tokens_and_env_precedence_without_exposing_values() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    fs::create_dir_all(&paths.app_data_dir).unwrap();
    fs::write(
        &paths.providers_file,
        serde_json::to_vec(&provider_key_fixture()).unwrap(),
    )
    .unwrap();
    let bearer = "model_provider = 'vendor'\n[model_providers.vendor]\nexperimental_bearer_token = 'test-key-backup-not-real'\n";
    fs::write(paths.codex_home.join("bearer.config.toml"), bearer).unwrap();
    fs::write(
        paths.codex_home.join("dual.config.toml"),
        format!("{bearer}env_key = 'MISSING_API_KEY'\n"),
    )
    .unwrap();
    let service = service_at(paths.clone(), Arc::new(FakeEnvironment::default()));
    let list = serde_json::to_value(service.list().unwrap()).unwrap();
    let token = &list["profiles"][0];
    assert_eq!(token["problem"], json!(null));
    assert_eq!(token["keyStatus"]["authMode"], json!("bearerToken"));
    assert_eq!(token["keyStatus"]["presence"], json!("set"));
    assert_eq!(token["keyStatus"]["matchedKeyName"], json!("备用"));
    assert!(token["keyStatus"].get("user").is_none());
    let dual = &list["profiles"][1];
    assert_eq!(dual["keyStatus"]["authMode"], json!("envKey"));
    assert_eq!(dual["keyStatus"]["user"], json!("notDetected"));
    assert_eq!(dual["keyStatus"]["shadowedToken"], json!(true));
    assert!(!list.to_string().contains("test-key-"));
    assert_eq!(
        fs::read_to_string(paths.codex_home.join("bearer.config.toml")).unwrap(),
        bearer
    );
}

#[test]
fn empty_tokens_are_editable_but_wrong_authentication_types_never_fall_back() {
    let (_temporary, paths) = temporary_paths();
    for (name, fields) in [
        ("empty", "experimental_bearer_token = ''"),
        (
            "invalid-env",
            "env_key = 42\nexperimental_bearer_token = 'test-key-shadowed-not-real'",
        ),
        (
            "invalid-token",
            "env_key = 'VALID_API_KEY'\nexperimental_bearer_token = 42",
        ),
    ] {
        fs::write(paths.codex_home.join(format!("{name}.config.toml")), format!("model_provider = 'vendor'\n[model_providers.vendor]\nbase_url = 'https://vendor.test'\n{fields}\n")).unwrap();
    }
    let service = service_at(paths, Arc::new(FakeEnvironment::default()));
    let listed = service.list().unwrap();
    assert_eq!(
        listed.profiles[0].key_status.as_ref().unwrap().presence,
        VariablePresence::NotDetected
    );
    assert!(service.prepare_key_edit("empty").is_ok());
    for profile in &listed.profiles[1..] {
        assert_eq!(
            profile.problem,
            Some(crate::models::cli_profile::ProfileProblem::InvalidConfiguration)
        );
        assert!(profile.key_status.is_none());
        assert!(service.prepare_key_edit(&profile.name).is_err());
    }
    assert!(
        !serde_json::to_string(&listed)
            .unwrap()
            .contains("test-key-")
    );
}

#[tokio::test]
async fn saves_direct_tokens_transactionally_without_using_windows_environment() {
    let (_temporary, paths) = temporary_paths();
    let source = "# keep original comment\nmodel_provider = 'vendor'\ncustom_top = 'keep'\n[model_providers.vendor]\nbase_url = 'https://vendor.test/v1'\nexperimental_bearer_token = 'test-key-before-not-real' # keep token comment\ncustom_provider = 42\n";
    let file = paths.codex_home.join("one.config.toml");
    fs::write(&file, source).unwrap();
    let environment = Arc::new(FakeEnvironment::default());
    *environment.fail_next_read.lock().unwrap() = true;
    let service = service_at(paths.clone(), environment.clone());
    let edit = service.prepare_key_edit("one").unwrap();
    let saved = service
        .save_key(SaveProfileKeyInput {
            profile_name: "one".into(),
            token: edit.token,
            new_key: "test-key-after-not-real".into(),
        })
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(saved).unwrap()["authMode"],
        "bearerToken"
    );
    let actual = fs::read_to_string(file).unwrap();
    let parsed: toml_edit::DocumentMut = actual.parse().unwrap();
    assert!(
        parsed["model_providers"]["vendor"]["experimental_bearer_token"].as_str()
            == Some("test-key-after-not-real")
    );
    assert!(actual.contains("# keep original comment"));
    assert!(actual.contains("# keep token comment"));
    assert!(actual.contains("custom_provider = 42"));
    assert!(*environment.fail_next_read.lock().unwrap());
    assert!(!*environment.notified.lock().unwrap());
    assert!(
        !paths.config_file.exists() && !paths.auth_file.exists() && !paths.providers_file.exists()
    );
    let backups = BackupService::new(paths.backups_dir.clone(), "test")
        .list_backups()
        .unwrap();
    assert_eq!(backups.backups.len(), 1);
    let snapshot = fs::read_to_string(
        paths
            .backups_dir
            .join(&backups.backups[0].directory_name)
            .join("profiles.json"),
    )
    .unwrap();
    assert!(snapshot.contains("test-key-before-not-real"));
}

#[tokio::test]
async fn token_edits_reject_stale_baselines_and_roll_back_partial_writes() {
    struct FailAfterProfileWrite;
    impl crate::services::transaction_service::FileOps for FailAfterProfileWrite {
        fn read_optional(&self, path: &std::path::Path) -> Result<Option<Vec<u8>>, AppError> {
            crate::services::transaction_service::StdFileOps.read_optional(path)
        }
        fn write(
            &self,
            path: &std::path::Path,
            bytes: &[u8],
            kind: crate::services::transaction_service::ManagedFileKind,
            phase: crate::services::transaction_service::WritePhase,
        ) -> Result<(), AppError> {
            use crate::services::transaction_service::{StdFileOps, WritePhase};
            StdFileOps.write(path, bytes, kind, phase)?;
            if phase == WritePhase::Forward
                && path
                    .file_name()
                    .is_some_and(|name| name == "one.config.toml")
            {
                return Err(AppError::new(
                    "TEST_PROFILE_WRITE",
                    "测试写入失败",
                    "injected profile failure",
                ));
            }
            Ok(())
        }
        fn remove_if_exists(
            &self,
            path: &std::path::Path,
            kind: crate::services::transaction_service::ManagedFileKind,
            phase: crate::services::transaction_service::WritePhase,
        ) -> Result<(), AppError> {
            crate::services::transaction_service::StdFileOps.remove_if_exists(path, kind, phase)
        }
    }
    let (_temporary, paths) = temporary_paths();
    let original = "model_provider = 'vendor'\n[model_providers.vendor]\nbase_url = 'https://vendor.test'\nexperimental_bearer_token = 'test-key-original-not-real'\n";
    let file = paths.codex_home.join("one.config.toml");
    fs::write(&file, original).unwrap();
    let service = CliProfileService::with_environment(
        TransactionService::with_file_ops(
            paths.clone(),
            BackupService::new(paths.backups_dir.clone(), "test"),
            Arc::new(FailAfterProfileWrite),
        ),
        Arc::new(FakeEnvironment::default()),
    );
    let edit = service.prepare_key_edit("one").unwrap();
    fs::write(&file, format!("{original}custom = 'external'\n")).unwrap();
    let error = service
        .save_key(SaveProfileKeyInput {
            profile_name: "one".into(),
            token: edit.token,
            new_key: "test-key-new-not-real".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROFILE_KEY_CONFLICT");
    assert!(!paths.backups_dir.exists());
    fs::write(&file, original).unwrap();
    let edit = service.prepare_key_edit("one").unwrap();
    let error = service
        .save_key(SaveProfileKeyInput {
            profile_name: "one".into(),
            token: edit.token.clone(),
            new_key: "test-key-new-not-real".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(error.code(), "TRANSACTION_FAILED_ROLLED_BACK");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    assert!(!format!("{error:?}").contains("test-key-"));
    assert_eq!(
        service
            .keep_current_key("one", &edit.token)
            .await
            .unwrap_err()
            .code(),
        "PROFILE_KEY_EDIT_EXPIRED"
    );
}

#[tokio::test]
async fn switching_inherited_auth_only_changes_the_current_profile() {
    let (_temporary, paths) = temporary_paths();
    let base = "model_provider = 'vendor'\n[model_providers.vendor]\nbase_url = 'https://vendor.test/v1'\nenv_key = 'SHARED_API_KEY'\ncustom_option = 42\n[model_providers.vendor.http_headers]\nX-Custom = 'keep'\n";
    fs::write(&paths.config_file, base).unwrap();
    for name in ["one", "two"] {
        fs::write(
            paths.codex_home.join(format!("{name}.config.toml")),
            "# inherit\n",
        )
        .unwrap();
    }
    let environment = Arc::new(FakeEnvironment::default());
    environment
        .users
        .lock()
        .unwrap()
        .insert("SHARED_API_KEY".into(), text("test-key-original-not-real"));
    let service = service_at(paths.clone(), environment.clone());
    let prepared = service.prepare_key_edit("one");
    assert!(
        prepared.is_ok(),
        "shared credentials should allow a local edit"
    );
    let target = service
        .prepare_key_edit_for_mode("one", Some(ProfileAuthMode::BearerToken))
        .unwrap();
    service
        .keep_current_key("one", &target.token)
        .await
        .unwrap();
    let catalog = CliProfileCatalog::read(&paths).unwrap();
    let one = catalog
        .profiles
        .iter()
        .find(|profile| profile.name == "one")
        .unwrap();
    assert_eq!(one.auth_mode, Some(ProfileAuthMode::BearerToken));
    assert!(
        one.bearer_token
            .as_ref()
            .is_some_and(|value| value.as_str() == "test-key-original-not-real")
    );
    assert!(one.variable.is_none());
    let effective = one.effective_provider.as_ref().unwrap();
    assert_eq!(effective["custom_option"].as_integer(), Some(42));
    assert_eq!(effective["http_headers"]["X-Custom"].as_str(), Some("keep"));
    assert_eq!(fs::read_to_string(&paths.config_file).unwrap(), base);
    assert_eq!(
        fs::read_to_string(paths.codex_home.join("two.config.toml")).unwrap(),
        "# inherit\n"
    );
    assert!(
        environment.user_value("SHARED_API_KEY").unwrap() == text("test-key-original-not-real")
    );
    let edit = service
        .prepare_key_edit_for_mode("one", Some(ProfileAuthMode::EnvKey))
        .unwrap();
    let variable = edit.variable.clone();
    service.keep_current_key("one", &edit.token).await.unwrap();
    let catalog = CliProfileCatalog::read(&paths).unwrap();
    let one = &catalog.profiles[0];
    assert_eq!(one.auth_mode, Some(ProfileAuthMode::EnvKey));
    assert!(!one.shadowed_token);
    assert_eq!(one.variable.as_deref(), Some(variable.as_str()));
    assert!(environment.user_value(&variable).unwrap() == text("test-key-original-not-real"));
}

#[test]
fn lists_bound_profiles_as_connection_managed_without_writing_state() {
    use crate::models::connection::{ConnectionBinding, ConnectionMetadata};
    use crate::services::provider_preference_service::{NamedBaseUrl, ProviderPreferenceStore};

    let (_temporary, paths) = temporary_paths();
    for (name, variable) in [
        ("bound-existing", "EXISTING_API_KEY"),
        ("bound-missing", "MISSING_API_KEY"),
        ("unbound", "UNBOUND_API_KEY"),
    ] {
        write_profile(&paths, name, variable);
    }
    let mut preferences = ProviderPreferenceStore::default();
    preferences.connections.profiles.insert(
        "connection".into(),
        ConnectionMetadata {
            name: "共享档案".into(),
            base_urls: vec![NamedBaseUrl {
                id: PRIMARY_KEY_ID.into(),
                name: "主地址".into(),
                url: "https://vendor.test".into(),
            }],
            revision: 1,
        },
    );
    for name in ["bound-existing", "bound-missing"] {
        preferences.connections.cli_bindings.insert(
            name.into(),
            ConnectionBinding {
                connection_id: "connection".into(),
                base_url_id: PRIMARY_KEY_ID.into(),
                api_key_id: BACKUP_KEY_ID.into(),
                auth_mode: Some(ProfileAuthMode::EnvKey),
                variable: Some(
                    if name == "bound-existing" {
                        "EXISTING_API_KEY"
                    } else {
                        "MISSING_API_KEY"
                    }
                    .into(),
                ),
                profile_sha256: None,
            },
        );
    }
    fs::create_dir_all(&paths.app_data_dir).unwrap();
    let original = serde_json::to_vec(&preferences).unwrap();
    fs::write(&paths.provider_preferences_file, &original).unwrap();
    let environment = Arc::new(FakeEnvironment {
        users: Mutex::new(BTreeMap::from([(
            "EXISTING_API_KEY".into(),
            text("test-key-bound-profile-not-real"),
        )])),
        ..Default::default()
    });
    let service = service_at(paths.clone(), environment.clone());
    let list = serde_json::to_value(service.list().unwrap()).unwrap();
    for name in ["bound-existing", "bound-missing"] {
        let profile = list["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|profile| profile["name"] == name)
            .unwrap();
        assert_eq!(
            profile["keyStatus"]["restriction"],
            json!("connectionManaged")
        );
        assert_eq!(
            profile["keyStatus"]["user"],
            json!(if name == "bound-existing" {
                "set"
            } else {
                "notDetected"
            })
        );
        assert_eq!(
            service.prepare_key_edit(name).unwrap_err().code(),
            "PROFILE_CONNECTION_MANAGED"
        );
    }
    let unbound = list["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|profile| profile["name"] == "unbound")
        .unwrap();
    assert_eq!(unbound["keyStatus"]["restriction"], json!(null));
    assert!(service.prepare_key_edit("unbound").is_ok());
    assert_eq!(
        fs::read(&paths.provider_preferences_file).unwrap(),
        original
    );
    assert_eq!(fs::read_dir(&paths.app_data_dir).unwrap().count(), 1);
    assert!(!paths.providers_file.exists());
    assert!(!paths.auth_file.exists());
    assert!(!paths.backups_dir.exists());
    assert!(
        environment.user_value("EXISTING_API_KEY").unwrap()
            == text("test-key-bound-profile-not-real")
    );
    assert!(!list.to_string().contains("test-key-"));
}

#[test]
fn list_rejects_invalid_connection_metadata_without_repairing_it() {
    let (_temporary, paths) = temporary_paths();
    write_profile(&paths, "fixture", "VENDOR_API_KEY");
    fs::create_dir_all(&paths.app_data_dir).unwrap();
    let original = b"invalid connection metadata";
    fs::write(&paths.provider_preferences_file, original).unwrap();
    let service = service_at(paths.clone(), Arc::new(FakeEnvironment::default()));

    assert_eq!(
        service.list().unwrap_err().code(),
        "INVALID_PROVIDER_PREFERENCES"
    );
    assert_eq!(
        fs::read(&paths.provider_preferences_file).unwrap(),
        original
    );
    assert_eq!(fs::read_dir(&paths.app_data_dir).unwrap().count(), 1);
    assert!(!paths.backups_dir.exists());
}

#[test]
fn exposes_only_named_key_summaries_for_an_exact_default_provider_id() {
    let (_temporary, paths) = temporary_paths();
    write_profile(&paths, "fixture", "VENDOR_API_KEY");
    write_default_provider_fixture(&paths);
    let service = service_at(paths.clone(), Arc::new(FakeEnvironment::default()));
    let secrets = ProviderSecretService::new(paths.providers_file.clone());
    let empty = serde_json::to_value(service.prepare_key_edit("fixture").unwrap()).unwrap();
    let store_created = paths.providers_file.exists();
    secrets.save_store(&provider_key_fixture()).unwrap();
    let edit = serde_json::to_value(service.prepare_key_edit("fixture").unwrap()).unwrap();
    assert_eq!(
        edit["providerKeys"],
        json!([{ "id": PRIMARY_KEY_ID, "name": "主用" }, { "id": BACKUP_KEY_ID, "name": "备用" }])
    );
    assert_eq!(empty["providerKeys"], json!([]));
    assert!(!store_created);

    let original = fs::read_to_string(&paths.config_file).unwrap();
    fs::write(&paths.config_file, original.replace(".vendor]", ".Vendor]")).unwrap();
    let edit = serde_json::to_value(service.prepare_key_edit("fixture").unwrap()).unwrap();
    assert_eq!(edit["providerKeys"], json!([]));

    fs::write(&paths.config_file, original).unwrap();
    let malformed = b"not a secret store fixture";
    fs::write(&paths.providers_file, malformed).unwrap();
    let edit = serde_json::to_value(service.prepare_key_edit("fixture").unwrap()).unwrap();
    assert_eq!(edit["providerKeys"], json!([]));
    assert_eq!(fs::read(&paths.providers_file).unwrap(), malformed);
    assert!(!paths.backups_dir.exists());
}

#[test]
fn lists_the_key_name_from_the_windows_user_value_only_for_the_same_provider() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    for (name, variable) in [
        ("fixture", "VENDOR_API_KEY"),
        ("shared-peer", "vendor_api_key"),
        ("other-provider", "OTHER_API_KEY"),
        ("not-exact", "DIFFERENT_API_KEY"),
        ("process-only", "PROCESS_API_KEY"),
    ] {
        write_profile(&paths, name, variable);
    }
    ProviderSecretService::new(paths.providers_file.clone())
        .save_store(&provider_key_fixture())
        .unwrap();
    let environment = Arc::new(FakeEnvironment {
        users: Mutex::new(BTreeMap::from([
            (
                "VENDOR_API_KEY".to_owned(),
                text("test-key-backup-not-real"),
            ),
            (
                "OTHER_API_KEY".to_owned(),
                text("test-key-other-provider-not-real"),
            ),
            (
                "DIFFERENT_API_KEY".to_owned(),
                text("test-key-backup-NOT-real"),
            ),
        ])),
        process: BTreeSet::from(["PROCESS_API_KEY".to_owned()]),
        ..Default::default()
    });
    let service = service_at(paths, environment);
    let list = serde_json::to_value(service.list().unwrap()).unwrap();
    let status = |name| {
        &list["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|profile| profile["name"] == name)
            .unwrap()["keyStatus"]
    };

    assert_eq!(status("fixture")["matchedUserKeyName"], json!("备用"));
    assert_eq!(status("fixture")["restriction"], json!("sharedVariable"));
    assert_eq!(status("shared-peer")["matchedUserKeyName"], json!("备用"));
    for name in ["other-provider", "not-exact", "process-only"] {
        assert_eq!(status(name).get("matchedUserKeyName"), Some(&json!(null)));
    }
    assert_eq!(status("process-only")["relayProcess"], json!("set"));
    let response = list.to_string();
    assert!(!response.contains("test-key-"));
    assert!(!response.contains(BACKUP_KEY_ID));
}

#[test]
fn lists_no_key_name_when_the_saved_source_is_missing_or_unusable() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    write_profile(&paths, "fixture", "VENDOR_API_KEY");
    let environment = Arc::new(FakeEnvironment {
        users: Mutex::new(BTreeMap::from([(
            "VENDOR_API_KEY".to_owned(),
            text("test-key-backup-not-real"),
        )])),
        ..Default::default()
    });
    let service = service_at(paths.clone(), environment);
    let status = || {
        let list = serde_json::to_value(service.list().unwrap()).unwrap();
        list["profiles"][0]["keyStatus"].clone()
    };

    let missing_store = status();
    assert_eq!(missing_store["user"], json!("set"));
    assert_eq!(missing_store.get("matchedUserKeyName"), Some(&json!(null)));
    assert!(!paths.app_data_dir.exists());

    fs::create_dir_all(&paths.app_data_dir).unwrap();
    let malformed = b"not a secret store fixture";
    fs::write(&paths.providers_file, malformed).unwrap();
    assert_eq!(status().get("matchedUserKeyName"), Some(&json!(null)));
    assert_eq!(fs::read(&paths.providers_file).unwrap(), malformed);
    assert_eq!(fs::read_dir(&paths.app_data_dir).unwrap().count(), 1);

    ProviderSecretService::new(paths.providers_file.clone())
        .save_store(&provider_key_fixture())
        .unwrap();
    let original = fs::read_to_string(&paths.config_file).unwrap();
    fs::write(&paths.config_file, original.replace(".vendor]", ".Vendor]")).unwrap();
    assert_eq!(status().get("matchedUserKeyName"), Some(&json!(null)));
}

#[test]
fn reports_scopes_and_edit_restrictions_without_serializing_values() {
    let (_temporary, paths) = temporary_paths();
    for (name, variable) in [
        ("set", "VENDOR_API_KEY"),
        ("other", "OTHER_TOKEN"),
        ("shared", "SHARED_TOKEN"),
        ("shared-peer", "shared_token"),
        ("machine", "MACHINE_API_KEY"),
        ("generic", "OPENAI_API_KEY"),
        ("unsupported", "UNSUPPORTED_TOKEN"),
        ("unavailable", "UNKNOWN_API_KEY"),
    ] {
        write_profile(&paths, name, variable);
    }
    let environment = FakeEnvironment {
        users: Mutex::new(BTreeMap::from([
            (
                "VENDOR_API_KEY".to_owned(),
                text("test-key-profile-not-real"),
            ),
            ("UNSUPPORTED_TOKEN".to_owned(), UserValue::Unsupported),
        ])),
        machine: BTreeSet::from(["MACHINE_API_KEY".to_owned()]),
        process: BTreeSet::from(["OTHER_TOKEN".to_owned()]),
        ..Default::default()
    };
    let list = service_at(paths.clone(), Arc::new(environment))
        .list()
        .unwrap();
    assert_eq!(list.profiles.len(), 8);
    let status = |name| {
        list.profiles
            .iter()
            .find(|profile| profile.name == name)
            .unwrap()
            .key_status
            .as_ref()
            .unwrap()
    };
    assert_eq!(status("set").user, Some(VariablePresence::Set));
    assert_eq!(
        status("set").relay_process,
        Some(VariablePresence::NotDetected)
    );
    assert_eq!(status("other").user, Some(VariablePresence::NotDetected));
    assert_eq!(status("other").relay_process, Some(VariablePresence::Set));
    assert_eq!(status("set").restriction, None);
    assert_eq!(
        status("shared").restriction,
        Some(KeyRestriction::SharedVariable)
    );
    assert_eq!(status("shared").shared_with, ["shared-peer"]);
    assert_eq!(
        status("machine").restriction,
        Some(KeyRestriction::SystemVariable)
    );
    assert_eq!(
        status("generic").restriction,
        Some(KeyRestriction::NotDedicated)
    );
    assert_eq!(
        status("unsupported").restriction,
        Some(KeyRestriction::UnsupportedValue)
    );
    assert_eq!(
        status("unavailable").user,
        Some(VariablePresence::Unavailable)
    );
    assert_eq!(
        status("unavailable").restriction,
        Some(KeyRestriction::EnvironmentUnavailable)
    );
    assert!(!serde_json::to_string(&list).unwrap().contains("test-key-"));
    assert!(!paths.app_data_dir.exists());
}

async fn save(
    service: &CliProfileService,
    edit: ProfileKeyEdit,
) -> Result<ProfileKeySaved, AppError> {
    service
        .save_key(SaveProfileKeyInput {
            token: edit.token,
            profile_name: edit.profile_name,
            new_key: "test-key-replacement-not-real".to_owned(),
        })
        .await
}

async fn apply_saved_key(
    service: &CliProfileService,
    edit: &ProfileKeyEdit,
    api_key_id: &str,
) -> Result<ProfileKeySaved, AppError> {
    service
        .apply_provider_key(ApplyProfileProviderKeyInput {
            profile_name: edit.profile_name.clone(),
            token: edit.token.clone(),
            api_key_id: api_key_id.to_owned(),
        })
        .await
}

#[tokio::test]
async fn applies_the_named_key_to_only_the_profile_variable_without_selecting_a_default_key() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    write_profile(&paths, "fixture", "VENDOR_API_KEY");
    write_profile(&paths, "peer", "OTHER_API_KEY");
    ProviderSecretService::new(paths.providers_file.clone())
        .save_store(&provider_key_fixture())
        .unwrap();
    fs::write(&paths.auth_file, b"auth fixture stays unchanged").unwrap();
    let unchanged = [
        &paths.config_file,
        &paths.auth_file,
        &paths.providers_file,
        &paths.provider_preferences_file,
        &paths.codex_home.join("fixture.config.toml"),
        &paths.codex_home.join("peer.config.toml"),
    ];
    let before = unchanged.map(|path| fs::read(path).ok());
    let environment = Arc::new(FakeEnvironment::default());
    environment
        .users
        .lock()
        .unwrap()
        .insert("OTHER_API_KEY".to_owned(), text("test-key-peer-not-real"));
    let service = service_at(paths.clone(), environment.clone());
    let edit = service.prepare_key_edit("fixture").unwrap();
    assert!(
        apply_saved_key(&service, &edit, BACKUP_KEY_ID)
            .await
            .unwrap()
            .windows_notified
    );
    assert!(environment.user_value("VENDOR_API_KEY").unwrap() == text("test-key-backup-not-real"));
    assert!(environment.user_value("OTHER_API_KEY").unwrap() == text("test-key-peer-not-real"));
    assert!(before == unchanged.map(|path| fs::read(path).ok()));
    let list = service.list().unwrap();
    assert!(!list.pending_write);
    let listed = serde_json::to_value(list).unwrap();
    assert_eq!(listed["profiles"][0]["name"], json!("fixture"));
    assert_eq!(
        listed["profiles"][0]["keyStatus"]["matchedUserKeyName"],
        json!("备用")
    );
    assert_eq!(
        apply_saved_key(&service, &edit, PRIMARY_KEY_ID)
            .await
            .unwrap_err()
            .code(),
        "PROFILE_KEY_EDIT_EXPIRED"
    );
}

#[tokio::test]
async fn rejects_other_provider_entries_and_deleted_renamed_or_replaced_keys() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    write_profile(&paths, "fixture", "VENDOR_API_KEY");
    let secrets = ProviderSecretService::new(paths.providers_file.clone());
    let store = provider_key_fixture();
    secrets.save_store(&store).unwrap();
    let environment = Arc::new(FakeEnvironment::default());
    let service = service_at(paths.clone(), environment.clone());
    let edit = service.prepare_key_edit("fixture").unwrap();
    let other_id = &store.providers["other"].selected_api_key_id;
    assert_eq!(
        apply_saved_key(&service, &edit, other_id)
            .await
            .unwrap_err()
            .code(),
        "PROFILE_PROVIDER_KEY_UNAVAILABLE"
    );

    let mut deleted = store.clone();
    deleted.providers.get_mut("vendor").unwrap().api_keys.pop();
    let mut renamed = store.clone();
    renamed.providers.get_mut("vendor").unwrap().api_keys[1].name = "新名称".to_owned();
    let mut replaced = store.clone();
    replaced.providers.get_mut("vendor").unwrap().api_keys[1].api_key =
        "test-key-rotated-not-real".to_owned();
    for changed in [deleted, renamed, replaced] {
        secrets.save_store(&store).unwrap();
        let edit = service.prepare_key_edit("fixture").unwrap();
        secrets.save_store(&changed).unwrap();
        assert_eq!(
            apply_saved_key(&service, &edit, BACKUP_KEY_ID)
                .await
                .unwrap_err()
                .code(),
            "PROFILE_PROVIDER_KEY_UNAVAILABLE"
        );
    }
    assert!(environment.user_value("VENDOR_API_KEY").unwrap() == UserValue::Missing);
    assert!(!service.list().unwrap().pending_write);
}

#[tokio::test]
async fn cancels_a_staged_profile_write_if_the_named_key_changes_before_commit() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    write_profile(&paths, "fixture", "VENDOR_API_KEY");
    let secrets = ProviderSecretService::new(paths.providers_file.clone());
    let mut store = provider_key_fixture();
    secrets.save_store(&store).unwrap();
    let environment = Arc::new(FakeEnvironment::default());
    let original = text("test-key-before-stage-not-real");
    environment
        .users
        .lock()
        .unwrap()
        .insert("VENDOR_API_KEY".to_owned(), original.clone());
    let service = service_at(paths, environment.clone());
    let edit = service.prepare_key_edit("fixture").unwrap();
    *environment.during_stage.lock().unwrap() = Some(Box::new(move || {
        store.providers.get_mut("vendor").unwrap().api_keys[1].api_key =
            "test-key-during-stage-not-real".to_owned();
        secrets.save_store(&store).unwrap();
    }));

    assert_eq!(
        apply_saved_key(&service, &edit, BACKUP_KEY_ID)
            .await
            .unwrap_err()
            .code(),
        "PROFILE_PROVIDER_KEY_UNAVAILABLE"
    );
    assert!(environment.user_value("VENDOR_API_KEY").unwrap() == original);
    assert!(!*environment.notified.lock().unwrap());
    assert!(!service.list().unwrap().pending_write);
}

#[tokio::test]
async fn sets_and_replaces_only_the_variable_bound_to_this_profile() {
    let (_temporary, paths) = temporary_paths();
    write_profile(&paths, "agentrouter", "VENDOR_API_KEY");
    write_profile(&paths, "qiandao", "OTHER_API_KEY");
    let configuration = fs::read(paths.codex_home.join("agentrouter.config.toml")).unwrap();
    fs::write(&paths.auth_file, b"fixture stays unchanged").unwrap();
    let environment = Arc::new(FakeEnvironment::default());
    environment
        .users
        .lock()
        .unwrap()
        .insert("OTHER_API_KEY".into(), text("test-key-other-not-real"));
    let service = service_at(paths.clone(), environment.clone());

    let edit = service.prepare_key_edit("agentrouter").unwrap();
    assert!(!edit.replaces_value);
    assert!(!paths.app_data_dir.exists());
    assert!(save(&service, edit).await.unwrap().windows_notified);
    assert!(
        environment.user_value("VENDOR_API_KEY").unwrap() == text("test-key-replacement-not-real")
    );
    assert!(environment.user_value("OTHER_API_KEY").unwrap() == text("test-key-other-not-real"));
    assert!(
        service
            .prepare_key_edit("agentrouter")
            .unwrap()
            .replaces_value
    );
    assert!(!service.list().unwrap().pending_write);
    assert_eq!(
        fs::read(paths.codex_home.join("agentrouter.config.toml")).unwrap(),
        configuration
    );
    assert_eq!(
        fs::read(&paths.auth_file).unwrap(),
        b"fixture stays unchanged"
    );
    assert!(!paths.config_file.exists());
    assert!(!paths.providers_file.exists());
    assert!(!paths.backups_dir.exists());
}

#[tokio::test]
async fn refuses_changed_config_changed_value_and_reused_edit_tokens() {
    let (_temporary, paths) = temporary_paths();
    write_profile(&paths, "agentrouter", "VENDOR_API_KEY");
    let environment = Arc::new(FakeEnvironment::default());
    let service = service_at(paths.clone(), environment.clone());
    let edit = service.prepare_key_edit("agentrouter").unwrap();
    environment
        .users
        .lock()
        .unwrap()
        .insert("VENDOR_API_KEY".into(), text("test-key-external-not-real"));
    let replay = edit.clone();
    assert_eq!(
        save(&service, edit).await.unwrap_err().code(),
        "PROFILE_KEY_CONFLICT"
    );
    assert_eq!(
        save(&service, replay).await.unwrap_err().code(),
        "PROFILE_KEY_EDIT_EXPIRED"
    );
    let edit = service.prepare_key_edit("agentrouter").unwrap();
    write_profile(&paths, "agentrouter", "CHANGED_API_KEY");
    assert_eq!(
        save(&service, edit).await.unwrap_err().code(),
        "PROFILE_KEY_CONFLICT"
    );
    assert!(
        environment.user_value("VENDOR_API_KEY").unwrap() == text("test-key-external-not-real")
    );
    assert!(environment.user_value("CHANGED_API_KEY").unwrap() == UserValue::Missing);
    assert!(!paths.app_data_dir.exists());
}

#[tokio::test]
async fn verifies_failed_saves_and_keeps_the_recovery_marker_when_outcome_is_unknown() {
    for fault in [
        SaveFault::Stage,
        SaveFault::Commit,
        SaveFault::ReadBack,
        SaveFault::CompetingWriter,
        SaveFault::Abort,
    ] {
        let (_temporary, paths) = temporary_paths();
        write_profile(&paths, "agentrouter", "VENDOR_API_KEY");
        let environment = Arc::new(FakeEnvironment::default());
        let old = if fault == SaveFault::Stage || fault == SaveFault::ReadBack {
            UserValue::Missing
        } else {
            text("test-key-original-not-real")
        };
        environment
            .users
            .lock()
            .unwrap()
            .insert("VENDOR_API_KEY".into(), old.clone());
        let service = service_at(paths.clone(), environment.clone());
        let edit = service.prepare_key_edit("agentrouter").unwrap();
        *environment.failure.lock().unwrap() = Some(fault);
        let error = save(&service, edit).await.unwrap_err();
        let unknown = matches!(fault, SaveFault::CompetingWriter | SaveFault::Abort);
        assert_eq!(
            error.code(),
            if unknown {
                "ROLLBACK_INCOMPLETE"
            } else {
                "PROFILE_KEY_WRITE_FAILED"
            }
        );
        assert_eq!(service.list().unwrap().pending_write, unknown);
        let actual = environment.user_value("VENDOR_API_KEY").unwrap();
        assert!(
            actual
                == if fault == SaveFault::CompetingWriter {
                    text("test-key-external-not-real")
                } else {
                    old
                }
        );
        assert!(!*environment.notified.lock().unwrap());
        if unknown {
            let markers = fs::read_dir(paths.app_data_dir.join("profile-env-pending")).unwrap();
            for marker in markers {
                let metadata = fs::read_to_string(marker.unwrap().path()).unwrap();
                assert!(!metadata.contains("test-key-"));
            }
        }
    }
}

#[test]
fn resolves_only_safe_exact_profile_files_inside_codex_home() {
    let (_temporary, paths) = temporary_paths();
    let service = service_at(paths.clone(), Arc::new(FakeEnvironment::default()));

    // 目录尚不存在时返回 CLI_PROFILE_NOT_FOUND
    fs::remove_dir_all(&paths.codex_home).unwrap();
    assert_eq!(
        service.resolve_profile_file("missing").unwrap_err().code(),
        "CLI_PROFILE_NOT_FOUND"
    );

    fs::create_dir_all(&paths.codex_home).unwrap();
    let valid_file = paths.codex_home.join("AgentRouter.config.toml");
    fs::write(
        &valid_file,
        "[model_providers\n# broken toml still openable",
    )
    .unwrap();
    let resolved = service.resolve_profile_file("AgentRouter").unwrap();
    assert_eq!(resolved, fs::canonicalize(&valid_file).unwrap());

    // 仅大小写不同不应被当作目标文件打开
    assert_eq!(
        service
            .resolve_profile_file("agentrouter")
            .unwrap_err()
            .code(),
        "CLI_PROFILE_NOT_FOUND"
    );

    // 缺失文件
    assert_eq!(
        service.resolve_profile_file("absent").unwrap_err().code(),
        "CLI_PROFILE_NOT_FOUND"
    );

    // 目录伪装为配置文件
    fs::create_dir(paths.codex_home.join("dirslot.config.toml")).unwrap();
    assert_eq!(
        service.resolve_profile_file("dirslot").unwrap_err().code(),
        "UNSAFE_PROFILE_PATH"
    );

    // 非法名称与路径穿越，且错误不回显恶意路径
    for invalid in [
        "",
        ".",
        "..",
        "..\\outside",
        "../outside",
        "nested/slot",
        "bad name",
        "AgentRouter.config.toml",
    ] {
        let error = service.resolve_profile_file(invalid).unwrap_err();
        assert_eq!(error.code(), "INVALID_CLI_PROFILE_NAME");
        assert!(!error.public_message().contains("outside"));
        assert!(!format!("{error:?}").contains("outside"));
    }
}

#[tokio::test]
async fn reorder_cli_profiles_persists_profile_and_group_order_with_backup_and_validation() {
    let (_temporary, paths) = temporary_paths();
    write_default_provider_fixture(&paths);
    write_profile(&paths, "alpha", "ALPHA_API_KEY");
    write_profile(&paths, "beta", "BETA_API_KEY");
    write_profile(&paths, "gamma", "GAMMA_API_KEY");
    // 含非法名称的外部文件不阻塞其余有效 Profile 排序
    fs::write(
        paths.codex_home.join("bad name.config.toml"),
        "model_provider = 'openai'\n",
    )
    .unwrap();
    let original_alpha = fs::read(paths.codex_home.join("alpha.config.toml")).unwrap();
    let original_config = fs::read(&paths.config_file).unwrap();

    let service = service_at(paths.clone(), Arc::new(FakeEnvironment::default()));
    let initial = service.list().unwrap();
    let initial_names: Vec<&str> = initial.profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(initial_names, ["alpha", "bad name", "beta", "gamma"]);
    assert!(initial.group_order.is_empty());

    // 1. 排序 Profile 顺序并检查事务备份
    let reordered = service
        .reorder(ReorderCliProfilesInput {
            profile_names: Some(vec!["gamma".into(), "alpha".into(), "beta".into()]),
            group_order: None,
            expected_files: initial.fingerprints.clone(),
        })
        .await
        .unwrap();
    let names_after: Vec<&str> = reordered.profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names_after, ["gamma", "alpha", "beta", "bad name"]);
    assert_eq!(
        fs::read(paths.codex_home.join("alpha.config.toml")).unwrap(),
        original_alpha
    );
    assert_eq!(fs::read(&paths.config_file).unwrap(), original_config);

    let backups = BackupService::new(paths.backups_dir.clone(), "0.1.0")
        .list_backups()
        .unwrap();
    assert_eq!(backups.backups.len(), 1);
    assert_eq!(
        backups.backups[0].metadata.operation,
        "reorder_cli_profiles"
    );

    // 2. 写入连接绑定后，排序分组顺序（unlinked 排在 connection:<id> 之前）
    let mut store = ProviderPreferenceService::new(paths.provider_preferences_file.clone())
        .load()
        .unwrap();
    store.connections.profiles.insert(
        "conn-a".into(),
        crate::models::connection::ConnectionMetadata {
            name: "共享档案 A".into(),
            base_urls: vec![crate::services::provider_preference_service::NamedBaseUrl {
                id: "legacy-default".into(),
                name: "默认".into(),
                url: "https://vendor.example.test/v1".into(),
            }],
            revision: 1,
        },
    );
    store.connections.cli_bindings.insert(
        "alpha".into(),
        crate::models::connection::ConnectionBinding {
            connection_id: "conn-a".into(),
            base_url_id: "legacy-default".into(),
            api_key_id: PRIMARY_KEY_ID.into(),
            auth_mode: Some(ProfileAuthMode::BearerToken),
            variable: None,
            profile_sha256: None,
        },
    );
    fs::write(
        &paths.provider_preferences_file,
        serialize_preferences(&store).unwrap(),
    )
    .unwrap();

    let after_bind = service.list().unwrap();
    let grouped = service
        .reorder(ReorderCliProfilesInput {
            profile_names: None,
            group_order: Some(vec!["unlinked".into(), "connection:conn-a".into()]),
            expected_files: after_bind.fingerprints.clone(),
        })
        .await
        .unwrap();
    assert_eq!(grouped.group_order, ["unlinked", "connection:conn-a"]);
    // 既有 Profile 顺序保持不变
    let names_kept: Vec<&str> = grouped.profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names_kept, ["gamma", "alpha", "beta", "bad name"]);

    // 3. 外部新增 Profile 文件时，新文件按字母序追加在已保存顺序之后
    write_profile(&paths, "delta", "DELTA_API_KEY");
    let with_new = service.list().unwrap();
    let names_with_new: Vec<&str> = with_new.profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names_with_new,
        ["gamma", "alpha", "beta", "bad name", "delta"]
    );

    // 4. 校验失败分支：空输入、缺失/重复/未知项、未知分组、过期指纹
    assert_eq!(
        service
            .reorder(ReorderCliProfilesInput {
                profile_names: None,
                group_order: None,
                expected_files: with_new.fingerprints.clone(),
            })
            .await
            .unwrap_err()
            .code(),
        "INVALID_CLI_PROFILE_ORDER"
    );
    assert_eq!(
        service
            .reorder(ReorderCliProfilesInput {
                profile_names: Some(vec!["gamma".into(), "alpha".into()]),
                group_order: None,
                expected_files: with_new.fingerprints.clone(),
            })
            .await
            .unwrap_err()
            .code(),
        "INVALID_CLI_PROFILE_ORDER"
    );
    assert_eq!(
        service
            .reorder(ReorderCliProfilesInput {
                profile_names: None,
                group_order: Some(vec!["connection:missing".into(), "unlinked".into()]),
                expected_files: with_new.fingerprints.clone(),
            })
            .await
            .unwrap_err()
            .code(),
        "INVALID_CLI_PROFILE_ORDER"
    );
    let mut stale = with_new.fingerprints.clone();
    stale.preferences.sha256 = Some("stale-hash".into());
    assert_eq!(
        service
            .reorder(ReorderCliProfilesInput {
                profile_names: Some(vec![
                    "delta".into(),
                    "gamma".into(),
                    "alpha".into(),
                    "beta".into(),
                ]),
                group_order: None,
                expected_files: stale,
            })
            .await
            .unwrap_err()
            .code(),
        "EXTERNAL_MODIFICATION_CONFLICT"
    );
}
