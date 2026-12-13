#![allow(linker_messages)]

use crate::app_state::AppState;
use crate::infrastructure::path_service::{PathMode, resolve_paths};
use crate::infrastructure::safe_log::init_logging;
use crate::services::autostart_service::AutostartService;
use crate::services::file_watch_service::FileWatchService;
use crate::services::self_check_service::SystemCodexCommandProbe;
use crate::tauri_autostart_backend::TauriAutostartBackend;
use crate::tray::TauriFileWatchSink;
use codex_relay_core::initialize_tls_provider;
use std::sync::Arc;
use tauri::Manager;

pub mod app_state;
pub mod commands;
pub use codex_relay_core::{error, models};
pub mod infrastructure;
pub mod services;
pub mod tauri_autostart_backend;
pub mod tray;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    initialize_tls_provider().expect("failed to install the rustls ring crypto provider");
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _cwd| {
                let _ = tray::show_main_window(app);
            },
        ))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--autostart")
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            tray::create_initial_tray(app.handle())?;

            let paths = resolve_paths(PathMode::Production)?;
            let log_guard = init_logging(&paths.logs_dir)?;
            let autostart_service =
                AutostartService::new(Arc::new(TauriAutostartBackend::new(app.handle().clone())));
            let state = AppState::new(
                paths.clone(),
                app.package_info().version.to_string(),
                autostart_service,
                Arc::new(SystemCodexCommandProbe),
            )?;
            let settings = state.settings_service.load_or_create()?;
            app.manage(state);

            let managed = app.state::<AppState>();
            managed.hold_log_guard(log_guard)?;
            let file_watch = FileWatchService::start(
                paths,
                Arc::new(TauriFileWatchSink::new(app.handle().clone())),
            )?;
            managed.install_file_watch_service(file_watch)?;

            tray::refresh_tray_from_disk(app.handle())?;
            tray::restore_window_bounds(app.handle(), &settings.window);
            let arguments = std::env::args().collect::<Vec<_>>();
            if tray::should_show_window(tray::is_autostart_launch(&arguments), &settings) {
                tray::show_main_window(app.handle())?;
            }
            tray::run_startup_checks(app.handle());
            Ok(())
        })
        .on_window_event(tray::handle_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::connection_commands::list_connection_profiles,
            commands::connection_commands::prepare_connection_reference_repair,
            commands::connection_commands::clear_missing_connection_reference,
            commands::connection_commands::rebind_connection_reference,
            commands::connection_commands::get_connection_keys_for_management,
            commands::connection_commands::create_connection_profile,
            commands::connection_commands::save_connection_base_urls,
            commands::connection_commands::save_connection_api_keys,
            commands::connection_commands::bind_global_connection,
            commands::connection_commands::bind_cli_connection,
            commands::connection_commands::create_cli_profiles,
            commands::connection_commands::delete_cli_profile,
            commands::connection_commands::update_cli_profile_model_options,
            commands::connection_commands::fetch_cli_profile_models,
            commands::connection_commands::apply_cli_profile_model,
            commands::connection_commands::apply_cli_profile_reasoning_effort,
            commands::connection_commands::delete_connection_profile,
            commands::cli_profile_commands::list_cli_profiles,
            commands::cli_profile_commands::prepare_profile_key_edit,
            commands::cli_profile_commands::save_profile_key,
            commands::cli_profile_commands::keep_profile_key,
            commands::cli_profile_commands::apply_profile_provider_key,
            commands::cli_profile_commands::open_profile_environment_settings,
            commands::cli_profile_commands::open_cli_profile_file,
            commands::cli_profile_commands::reorder_cli_profiles,
            commands::provider_commands::list_providers,
            commands::provider_commands::reorder_providers,
            commands::provider_commands::get_provider_api_keys_for_management,
            commands::provider_commands::create_provider,
            commands::provider_commands::update_provider,
            commands::provider_commands::save_provider_base_urls,
            commands::provider_commands::select_provider_base_url,
            commands::provider_commands::save_provider_api_keys,
            commands::provider_commands::select_provider_api_key,
            commands::provider_commands::update_provider_preference,
            commands::provider_commands::update_provider_fast,
            commands::provider_commands::delete_provider,
            commands::provider_commands::switch_provider,
            commands::provider_commands::import_current_auth_key,
            commands::provider_availability_commands::test_provider_api,
            commands::provider_availability_commands::test_provider_codex_compatibility,
            commands::provider_availability_commands::cancel_provider_test,
            commands::settings_commands::get_settings,
            commands::settings_commands::save_settings,
            commands::settings_commands::set_autostart,
            commands::settings_commands::open_codex_directory,
            commands::settings_commands::exit_application,
            commands::backup_commands::list_backups,
            commands::backup_commands::open_backup_file,
            commands::backup_commands::restore_backup,
            commands::self_check_commands::run_critical_self_check,
            commands::self_check_commands::run_extended_self_check,
            commands::self_check_commands::acknowledge_self_check_baseline,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Codex Relay");
    app.run(|app, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            let tray_exit_requested = app
                .try_state::<AppState>()
                .map(|state| state.tray_runtime.exit_requested())
                .unwrap_or(false);
            if !tray_exit_requested {
                api.prevent_exit();
            }
        }
    });
}
