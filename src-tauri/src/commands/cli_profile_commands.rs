use crate::app_state::AppState;
use crate::commands::command_result;
use crate::error::CommandResult;
use crate::models::cli_profile::{
    ApplyProfileProviderKeyInput, CliProfileList, ProfileAuthMode, ProfileKeyEdit, ProfileKeySaved,
    ReorderCliProfilesInput, SaveProfileKeyInput,
};
use tauri::ipc::InvokeError;

pub(crate) fn list_cli_profiles_inner(state: &AppState) -> CommandResult<CliProfileList> {
    command_result(state.cli_profile_service.list())
}

#[tauri::command]
pub fn list_cli_profiles(state: tauri::State<'_, AppState>) -> CommandResult<CliProfileList> {
    list_cli_profiles_inner(&state)
}

pub(crate) fn prepare_profile_key_edit_inner(
    state: &AppState,
    profile_name: &str,
) -> CommandResult<ProfileKeyEdit> {
    command_result(state.cli_profile_service.prepare_key_edit(profile_name))
}

#[tauri::command]
pub fn prepare_profile_key_edit(
    state: tauri::State<'_, AppState>,
    profile_name: String,
    auth_mode: Option<ProfileAuthMode>,
) -> CommandResult<ProfileKeyEdit> {
    if auth_mode.is_none() {
        prepare_profile_key_edit_inner(&state, &profile_name)
    } else {
        command_result(
            state
                .cli_profile_service
                .prepare_key_edit_for_mode(&profile_name, auth_mode),
        )
    }
}

#[tauri::command]
pub async fn save_profile_key(
    state: tauri::State<'_, AppState>,
    input: SaveProfileKeyInput,
) -> Result<CommandResult<ProfileKeySaved>, InvokeError> {
    Ok(command_result(
        state.cli_profile_service.save_key(input).await,
    ))
}

#[tauri::command]
pub async fn keep_profile_key(
    state: tauri::State<'_, AppState>,
    profile_name: String,
    token: String,
) -> Result<CommandResult<ProfileKeySaved>, InvokeError> {
    Ok(command_result(
        state
            .cli_profile_service
            .keep_current_key(&profile_name, &token)
            .await,
    ))
}

#[tauri::command]
pub async fn apply_profile_provider_key(
    state: tauri::State<'_, AppState>,
    input: ApplyProfileProviderKeyInput,
) -> Result<CommandResult<ProfileKeySaved>, InvokeError> {
    Ok(command_result(
        state.cli_profile_service.apply_provider_key(input).await,
    ))
}

#[tauri::command]
pub fn open_profile_environment_settings(state: tauri::State<'_, AppState>) -> CommandResult<()> {
    command_result(state.cli_profile_service.open_settings())
}

pub(crate) fn open_cli_profile_file_inner(
    state: &AppState,
    profile_name: String,
) -> CommandResult<()> {
    command_result(state.open_cli_profile_file(&profile_name))
}

#[tauri::command]
pub fn open_cli_profile_file(
    state: tauri::State<'_, AppState>,
    profile_name: String,
) -> CommandResult<()> {
    open_cli_profile_file_inner(&state, profile_name)
}

pub(crate) async fn reorder_cli_profiles_inner(
    state: &AppState,
    input: ReorderCliProfilesInput,
) -> CommandResult<CliProfileList> {
    let application_write = match state.begin_application_write() {
        Ok(application_write) => application_write,
        Err(error) => return CommandResult::failure(&error),
    };
    let result = command_result(state.cli_profile_service.reorder(input).await);
    application_write.finish(result.success);
    result
}

#[tauri::command]
pub async fn reorder_cli_profiles(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: ReorderCliProfilesInput,
) -> Result<CommandResult<CliProfileList>, InvokeError> {
    let result = reorder_cli_profiles_inner(&state, input).await;
    if result.success {
        crate::tray::after_provider_mutation(&app, "CLI Profiles 顺序已保存。", false);
    }
    Ok(result)
}
