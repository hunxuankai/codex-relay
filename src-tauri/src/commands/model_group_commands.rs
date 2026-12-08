use crate::app_state::AppState;
use crate::commands::command_result;
use crate::error::CommandResult;
use crate::models::model_discovery::{ModelDiscoveryBatch, StartModelDiscoveryInput};
use crate::models::model_groups::{ModelGroupPlan, PrepareModelGroupsInput, SavedModelGroupState};
use tauri::ipc::InvokeError;

#[tauri::command]
pub async fn start_cli_model_discovery(
    state: tauri::State<'_, AppState>,
    input: StartModelDiscoveryInput,
) -> Result<CommandResult<ModelDiscoveryBatch>, InvokeError> {
    Ok(command_result(state.model_discovery_service.start(input)))
}
#[tauri::command]
pub fn get_cli_model_discovery(
    state: tauri::State<'_, AppState>,
    batch_id: String,
) -> CommandResult<ModelDiscoveryBatch> {
    command_result(state.model_discovery_service.get(&batch_id))
}
#[tauri::command]
pub fn cancel_cli_model_discovery(
    state: tauri::State<'_, AppState>,
    batch_id: String,
) -> CommandResult<()> {
    command_result(state.model_discovery_service.cancel(&batch_id))
}
#[tauri::command]
pub fn list_cli_model_groups(
    state: tauri::State<'_, AppState>,
) -> CommandResult<Vec<SavedModelGroupState>> {
    command_result(state.group_launch_service.saved())
}
#[tauri::command]
pub fn prepare_cli_model_groups(
    state: tauri::State<'_, AppState>,
    input: PrepareModelGroupsInput,
) -> CommandResult<ModelGroupPlan> {
    command_result(state.group_launch_service.prepare(input))
}
#[tauri::command]
pub async fn apply_cli_model_groups(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    plan_id: String,
) -> Result<CommandResult<Vec<SavedModelGroupState>>, InvokeError> {
    let guard = match state.begin_application_write() {
        Ok(guard) => guard,
        Err(error) => return Ok(CommandResult::failure(&error)),
    };
    let result = command_result(state.group_launch_service.apply(&plan_id).await);
    drop(guard);
    if result.success {
        crate::tray::after_provider_mutation(
            &app,
            "模型分组启动配置已保存，请重新打开终端。",
            false,
        );
    }
    Ok(result)
}
#[tauri::command]
pub fn get_cli_model_group_command(
    state: tauri::State<'_, AppState>,
    profile_name: String,
    model: String,
) -> CommandResult<String> {
    command_result(state.group_launch_service.command(&profile_name, &model))
}
