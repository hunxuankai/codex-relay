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
pub fn prepare_connection_reference_repair(
    state: tauri::State<'_, AppState>,
    input: PrepareConnectionReferenceRepairInput,
) -> CommandResult<ConnectionReferenceRepair> {
    command_result(
        state
            .provider_service
            .connection_service()
            .prepare_reference_repair(input),
    )
}

#[tauri::command]
pub async fn clear_missing_connection_reference(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    repair_token: String,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .clear_missing_reference(&repair_token)
            .await,
    );
    guard.finish(result.success);
    if result.success {
        crate::tray::after_provider_mutation(&app, "旧引用记录已清理，连接档案已保留。", false);
    }
    Ok(result)
}

#[tauri::command]
pub async fn rebind_connection_reference(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: RebindConnectionReferenceInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .rebind_reference(input)
            .await,
    );
    guard.finish(result.success);
    if result.success {
        crate::tray::after_provider_mutation(
            &app,
            "关联已重新核对并保存，请重新启动 Codex。",
            false,
        );
    }
    Ok(result)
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
    guard.finish(result.success);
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
    guard.finish(result.success);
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
    guard.finish(result.success);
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
    guard.finish(result.success);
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
    guard.finish(result.success);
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
    guard.finish(result.success);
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
    guard.finish(result.success);
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profile 已删除。", false);
    }
    Ok(result)
}

pub(crate) async fn update_cli_profile_model_options_inner(
    state: &AppState,
    input: UpdateCliProfileModelOptionsInput,
) -> CommandResult<ConnectionList> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return CommandResult::failure(&error),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .update_cli_profile_model_options(input)
            .await,
    );
    guard.finish(result.success);
    result
}

#[tauri::command]
pub async fn update_cli_profile_model_options(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: UpdateCliProfileModelOptionsInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let result = update_cli_profile_model_options_inner(&state, input).await;
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profile 模型候选已保存。", false);
    }
    Ok(result)
}

pub(crate) async fn fetch_cli_profile_models_inner(
    state: &AppState,
    input: FetchCliProfileModelsInput,
) -> CommandResult<ConnectionList> {
    let before = state.current_managed_file_fingerprints();
    let service = state.provider_service.connection_service();
    let result = command_result(
        service
            .fetch_cli_profile_models(input, || state.begin_application_write())
            .await,
    );
    if result.success {
        state.sync_self_check_baseline_after_write(before.as_ref());
    }
    result
}

#[tauri::command]
pub async fn fetch_cli_profile_models(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: FetchCliProfileModelsInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let result = fetch_cli_profile_models_inner(&state, input).await;
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profile 模型列表已更新。", false);
    }
    Ok(result)
}

pub(crate) async fn apply_cli_profile_model_inner(
    state: &AppState,
    input: ApplyCliProfileModelInput,
) -> CommandResult<ConnectionList> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return CommandResult::failure(&error),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .apply_cli_profile_model(input)
            .await,
    );
    guard.finish(result.success);
    result
}

#[tauri::command]
pub async fn apply_cli_profile_model(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: ApplyCliProfileModelInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let result = apply_cli_profile_model_inner(&state, input).await;
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profile 默认模型已更新。", false);
    }
    Ok(result)
}

pub(crate) async fn apply_cli_profile_reasoning_effort_inner(
    state: &AppState,
    input: ApplyCliProfileReasoningEffortInput,
) -> CommandResult<ConnectionList> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return CommandResult::failure(&error),
    };
    let result = command_result(
        state
            .provider_service
            .connection_service()
            .apply_cli_profile_reasoning_effort(input)
            .await,
    );
    guard.finish(result.success);
    result
}

#[tauri::command]
pub async fn apply_cli_profile_reasoning_effort(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: ApplyCliProfileReasoningEffortInput,
) -> Result<CommandResult<ConnectionList>, InvokeError> {
    let result = apply_cli_profile_reasoning_effort_inner(&state, input).await;
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profile 推理等级已更新。", false);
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
    guard.finish(result.success);
    if result.success {
        crate::tray::after_provider_mutation(&app, "连接档案已删除。", false);
    }
    Ok(result)
}
