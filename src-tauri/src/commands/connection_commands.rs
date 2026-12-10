use crate::app_state::AppState;
use crate::commands::command_result;
use crate::error::CommandResult;
use crate::infrastructure::file_fingerprint::FileSetFingerprint;
use crate::models::connection::*;
use crate::models::provider::ProviderApiKeyManagementState;
use tauri::ipc::InvokeError;

#[tauri::command]
pub fn list_connection_profiles(
    state: tauri::State<'_, AppState>,
) -> CommandResult<ConnectionList> {
    command_result(state.provider_service.connection_service().list())
}

#[tauri::command]
pub fn get_connection_keys_for_management(
    state: tauri::State<'_, AppState>,
    connection_id: String,
) -> CommandResult<ProviderApiKeyManagementState> {
    command_result(
        state
            .provider_service
            .connection_service()
            .keys_for_management(&connection_id),
    )
}

#[tauri::command]
pub async fn create_connection_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: CreateConnectionInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .create(input)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "连接档案及关联配置已保存。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn save_connection_base_urls(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: SaveConnectionUrlsInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .save_urls(input)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "连接档案及关联配置已保存。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn save_connection_api_keys(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: SaveConnectionKeysInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .save_keys(input)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "连接档案及关联配置已保存。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn bind_global_connection(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: BindConnectionInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .bind_global(input)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "连接档案及关联配置已保存。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn bind_cli_connection(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: BindConnectionInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .bind_cli(input)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "连接档案及关联配置已保存。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn create_cli_profiles(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: CreateCliProfilesInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .create_cli_profiles(input)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profiles 已创建。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn delete_cli_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    profile_name: String,
    expected_files: FileSetFingerprint,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .delete_cli_profile(&profile_name, expected_files)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profile 已删除。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn delete_connection_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    connection_id: String,
    expected_files: FileSetFingerprint,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .delete(&connection_id, expected_files)
            .await,
    );
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(&app, "连接档案已删除。", false);
    }
    Ok(result)
}
