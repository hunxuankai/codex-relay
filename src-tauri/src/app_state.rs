use crate::error::AppError;
use crate::infrastructure::file_fingerprint::FileSetFingerprint;
use crate::infrastructure::path_service::AppPaths;
use crate::infrastructure::safe_log::LogGuard;
use crate::models::backup::BackupFileName;
use crate::models::settings::{Settings, SettingsState};
use crate::services::autostart_service::AutostartService;
use crate::services::cli_profile_service::CliProfileService;
use crate::services::file_watch_service::{ApplicationWriteGuard, FileWatchService};
use crate::services::provider_availability_service::ProviderAvailabilityService;
use crate::services::provider_service::ProviderService;
use crate::services::self_check_service::{CodexCommandProbe, SelfCheckService};
use crate::services::settings_service::SettingsService;
use crate::tray::TrayRuntime;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

pub struct AppState {
    pub paths: AppPaths,
    pub provider_service: ProviderService,
    pub cli_profile_service: CliProfileService,
    pub provider_availability_service: ProviderAvailabilityService,
    pub settings_service: SettingsService,
    pub autostart_service: AutostartService,
    pub self_check_service: SelfCheckService,
    pub tray_runtime: TrayRuntime,
    file_watch_service: Mutex<Option<FileWatchService>>,
    log_guard: Mutex<Option<LogGuard>>,
}

impl AppState {
    pub fn new(
        paths: AppPaths,
        app_version: impl Into<String>,
        autostart_service: AutostartService,
        codex_probe: Arc<dyn CodexCommandProbe>,
    ) -> Result<Self, AppError> {
        let app_version = app_version.into();
        let settings_service = SettingsService::new(paths.clone());
        settings_service.bootstrap()?;
        let provider_service = ProviderService::new(paths.clone(), app_version.clone());
        let cli_profile_service = provider_service.cli_profile_service();
        let provider_availability_service = ProviderAvailabilityService::new(
            provider_service.clone(),
            settings_service.clone(),
            app_version.clone(),
        );
        let self_check_service = SelfCheckService::new(
            paths.clone(),
            settings_service.clone(),
            autostart_service.clone(),
            codex_probe,
            app_version,
        );
        Ok(Self {
            paths,
            provider_service,
            cli_profile_service,
            provider_availability_service,
            settings_service,
            autostart_service,
            self_check_service,
            tray_runtime: TrayRuntime::default(),
            file_watch_service: Mutex::new(None),
            log_guard: Mutex::new(None),
        })
    }

    pub fn install_file_watch_service(&self, service: FileWatchService) -> Result<(), AppError> {
        *self.file_watch_service.lock().map_err(|_| {
            AppError::new(
                "FILE_WATCH_STATE_FAILED",
                "无法保存配置文件监控状态。",
                "file-watch service lock poisoned",
            )
        })? = Some(service);
        Ok(())
    }

    pub fn hold_log_guard(&self, guard: LogGuard) -> Result<(), AppError> {
        *self.log_guard.lock().map_err(|_| {
            AppError::new(
                "LOG_STATE_FAILED",
                "无法保存软件日志状态。",
                "log guard lock poisoned",
            )
        })? = Some(guard);
        Ok(())
    }

    pub fn begin_application_write(&self) -> Result<ManagedWriteGuard, AppError> {
        let watch_guard = {
            let service = self.file_watch_service.lock().map_err(|_| {
                AppError::new(
                    "FILE_WATCH_STATE_FAILED",
                    "无法更新配置文件监控状态。",
                    "file-watch service lock poisoned",
                )
            })?;
            service
                .as_ref()
                .map(FileWatchService::begin_application_write)
                .transpose()?
        };
        let before = self.current_managed_file_fingerprints();
        Ok(ManagedWriteGuard {
            watch_guard,
            before,
            self_check_service: self.self_check_service.clone(),
            paths: self.paths.clone(),
        })
    }

    pub fn current_managed_file_fingerprints(&self) -> Option<FileSetFingerprint> {
        FileSetFingerprint::from_paths(
            &self.paths.config_file,
            &self.paths.auth_file,
            &self.paths.providers_file,
            &self.paths.provider_preferences_file,
        )
        .ok()
    }

    pub fn sync_self_check_baseline_after_write(&self, before: Option<&FileSetFingerprint>) {
        if let Some(after) = self.current_managed_file_fingerprints() {
            self.self_check_service
                .sync_baseline_for_application_write(before, &after);
        }
    }

    pub fn shutdown_runtime_services(&self) {
        let file_watch = self
            .file_watch_service
            .lock()
            .ok()
            .and_then(|mut service| service.take());
        drop(file_watch);
        let log_guard = self
            .log_guard
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        drop(log_guard);
    }

    pub fn settings_state(&self) -> Result<SettingsState, AppError> {
        let settings = self.settings_service.load_or_create()?;
        let autostart = self.autostart_service.inspect(settings.autostart_enabled)?;
        Ok(SettingsState {
            settings,
            autostart,
        })
    }

    pub fn save_settings(&self, mut settings: Settings) -> Result<SettingsState, AppError> {
        let actual = self
            .autostart_service
            .inspect(settings.autostart_enabled)?
            .actual_enabled;
        settings.autostart_enabled = actual;
        self.settings_service.update(|current| {
            current.autostart_enabled = settings.autostart_enabled;
            current.tray_only_on_autostart = settings.tray_only_on_autostart;
            current.close_to_tray = settings.close_to_tray;
            current.show_window_on_manual_start = settings.show_window_on_manual_start;
            current.first_run_completed = settings.first_run_completed;
            current.network_proxy = settings.network_proxy.clone();
        })?;
        self.settings_state()
    }

    pub fn set_autostart(&self, enabled: bool) -> Result<SettingsState, AppError> {
        let actual = self.autostart_service.set_enabled(enabled)?;
        self.settings_service
            .update(|settings| settings.autostart_enabled = actual)?;
        self.settings_state()
    }

    pub fn open_codex_directory(&self) -> Result<(), AppError> {
        Command::new("explorer.exe")
            .arg(&self.paths.codex_home)
            .spawn()
            .map(|_| ())
            .map_err(|error| {
                AppError::new(
                    "OPEN_DIRECTORY_FAILED",
                    "无法打开 Codex 配置目录。",
                    error.to_string(),
                )
            })
    }

    pub fn open_backup_file(
        &self,
        directory_name: &str,
        file_name: BackupFileName,
    ) -> Result<(), AppError> {
        let path = self
            .provider_service
            .resolve_backup_file(directory_name, file_name)?;
        notepad_command(&path).spawn().map(|_| ()).map_err(|error| {
            AppError::new(
                "OPEN_BACKUP_FILE_FAILED",
                "无法使用记事本打开备份文件。",
                error.to_string(),
            )
        })
    }

    pub fn open_cli_profile_file(&self, profile_name: &str) -> Result<(), AppError> {
        let path = self
            .cli_profile_service
            .resolve_profile_file(profile_name)?;
        notepad_command(&path).spawn().map(|_| ()).map_err(|error| {
            AppError::new(
                "OPEN_CLI_PROFILE_FILE_FAILED",
                "无法使用记事本打开 CLI Profile 配置文件。",
                error.to_string(),
            )
        })
    }
}

pub struct ManagedWriteGuard {
    watch_guard: Option<ApplicationWriteGuard>,
    before: Option<FileSetFingerprint>,
    self_check_service: SelfCheckService,
    paths: AppPaths,
}

impl ManagedWriteGuard {
    pub fn finish(self, succeeded: bool) {
        if succeeded
            && let Ok(after) = FileSetFingerprint::from_paths(
                &self.paths.config_file,
                &self.paths.auth_file,
                &self.paths.providers_file,
                &self.paths.provider_preferences_file,
            )
        {
            self.self_check_service
                .sync_baseline_for_application_write(self.before.as_ref(), &after);
        }
        drop(self.watch_guard);
    }

    pub fn finish_full_sync(self, succeeded: bool) {
        if succeeded
            && let Ok(after) = FileSetFingerprint::from_paths(
                &self.paths.config_file,
                &self.paths.auth_file,
                &self.paths.providers_file,
                &self.paths.provider_preferences_file,
            )
        {
            self.self_check_service.sync_baseline_full(&after);
        }
        drop(self.watch_guard);
    }
}

fn notepad_command(path: &Path) -> Command {
    let mut command = Command::new("notepad.exe");
    command.arg(path);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notepad_command_uses_the_file_as_its_only_argument() {
        let path = Path::new(r"C:\safe backup\auth.json");
        let command = notepad_command(path);

        assert_eq!(command.get_program(), "notepad.exe");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            vec![path.as_os_str()]
        );
    }
}
