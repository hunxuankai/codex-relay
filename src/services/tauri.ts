import { invoke } from '@tauri-apps/api/core'
import { listen, type Event, type UnlistenFn } from '@tauri-apps/api/event'
import { getVersion } from '@tauri-apps/api/app'
import { check, type DownloadEvent } from '@tauri-apps/plugin-updater'
import type { BackupFileName, BackupInventory } from '../types/backup'
import type {
  ApplyProfileProviderKeyInput,
  CliProfileList,
  ProfileAuthMode,
  ProfileKeyEdit,
  ProfileKeySaved,
  ReorderCliProfilesInput,
  SaveProfileKeyInput,
} from '../types/cliProfile'
import type { CommandResult } from '../types/command'
import type { HealthReport } from '../types/health'
import type { ProviderAvailabilityResult } from '../types/providerAvailability'
import type {
  CreateProviderInput,
  FileSetFingerprint,
  ImportCurrentApiKeyInput,
  ProviderApiKeyManagementState,
  ProviderListState,
  ProviderMutationOutcome,
  ReorderProvidersInput,
  SaveProviderApiKeysInput,
  SaveProviderBaseUrlsInput,
  SelectProviderApiKeyInput,
  SelectProviderBaseUrlInput,
  SwitchOutcome,
  UpdateProviderFastInput,
  UpdateProviderInput,
  UpdateProviderPreferenceInput,
} from '../types/provider'
import type { Settings, SettingsState } from '../types/settings'
import type { UpdateProgress, UpdateSession } from '../types/update'
import type {
  ApplyCliProfileModelInput,
  ApplyCliProfileReasoningEffortInput,
  BindConnectionInput,
  ConnectionList,
  ConnectionReferenceRepair,
  PrepareConnectionReferenceRepairInput,
  RebindConnectionReferenceInput,
  CreateCliProfilesInput,
  CreateConnectionInput,
  FetchCliProfileModelsInput,
  SaveConnectionKeysInput,
  SaveConnectionUrlsInput,
  UpdateCliProfileModelOptionsInput,
} from '../types/connection'

export const PROVIDERS_CHANGED_EVENT = 'providers-changed'
export const CONFIG_FILES_CHANGED_EVENT = 'config-files-changed'
export const SELF_CHECK_COMPLETED_EVENT = 'self-check-completed'
export const SETTINGS_CHANGED_EVENT = 'settings-changed'
export const APP_NOTIFICATION_EVENT = 'app-notification'

export class RelayCommandError extends Error {
  readonly code: string

  constructor(code: string, message: string) {
    super(message)
    this.name = 'RelayCommandError'
    this.code = code
  }

  toJSON() {
    return { code: this.code, message: this.message }
  }
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const result = args
    ? await invoke<CommandResult<T>>(command, args)
    : await invoke<CommandResult<T>>(command)
  if (result.success) {
    return result.data as T
  }
  throw new RelayCommandError(
    result.error?.code ?? 'UNKNOWN_ERROR',
    result.error?.message ?? '操作失败，请重试。',
  )
}

function subscribe<T>(eventName: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(eventName, (event: Event<T>) => handler(event.payload))
}

export function listProviders(): Promise<ProviderListState> {
  return call('list_providers')
}

export function listConnectionProfiles(): Promise<ConnectionList> { return call('list_connection_profiles') }
export function prepareConnectionReferenceRepair(input: PrepareConnectionReferenceRepairInput): Promise<ConnectionReferenceRepair> { return call('prepare_connection_reference_repair', { input }) }
export function clearMissingConnectionReference(repairToken: string): Promise<ConnectionList> { return call('clear_missing_connection_reference', { repairToken }) }
export function rebindConnectionReference(input: RebindConnectionReferenceInput): Promise<ConnectionList> { return call('rebind_connection_reference', { input }) }
export function createConnectionProfile(input: CreateConnectionInput): Promise<ConnectionList> { return call('create_connection_profile', { input }) }
export function saveConnectionBaseUrls(input: SaveConnectionUrlsInput): Promise<ConnectionList> { return call('save_connection_base_urls', { input }) }
export function saveConnectionApiKeys(input: SaveConnectionKeysInput): Promise<ConnectionList> { return call('save_connection_api_keys', { input }) }
export function getConnectionKeysForManagement(connectionId: string): Promise<ProviderApiKeyManagementState> { return call('get_connection_keys_for_management', { connectionId }) }
export function bindGlobalConnection(input: BindConnectionInput): Promise<ConnectionList> { return call('bind_global_connection', { input }) }
export function bindCliConnection(input: BindConnectionInput): Promise<ConnectionList> { return call('bind_cli_connection', { input }) }
export function createCliProfiles(input: CreateCliProfilesInput): Promise<ConnectionList> { return call('create_cli_profiles', { input }) }
export function deleteCliProfile(profileName: string, expectedFiles: FileSetFingerprint): Promise<ConnectionList> { return call('delete_cli_profile', { profileName, expectedFiles }) }
export function updateCliProfileModelOptions(input: UpdateCliProfileModelOptionsInput): Promise<ConnectionList> { return call('update_cli_profile_model_options', { input }) }
export function fetchCliProfileModels(input: FetchCliProfileModelsInput): Promise<ConnectionList> { return call('fetch_cli_profile_models', { input }) }
export function applyCliProfileModel(input: ApplyCliProfileModelInput): Promise<ConnectionList> { return call('apply_cli_profile_model', { input }) }
export function applyCliProfileReasoningEffort(input: ApplyCliProfileReasoningEffortInput): Promise<ConnectionList> { return call('apply_cli_profile_reasoning_effort', { input }) }
export function deleteConnectionProfile(connectionId: string, expectedFiles: FileSetFingerprint): Promise<ConnectionList> { return call('delete_connection_profile', { connectionId, expectedFiles }) }

export function listCliProfiles(): Promise<CliProfileList> {
  return call('list_cli_profiles')
}

export function prepareProfileKeyEdit(profileName: string, authMode?: ProfileAuthMode): Promise<ProfileKeyEdit> {
  return call('prepare_profile_key_edit', { profileName, ...(authMode ? { authMode } : {}) })
}

export function saveProfileKey(input: SaveProfileKeyInput): Promise<ProfileKeySaved> {
  return call('save_profile_key', { input })
}

export function keepProfileKey(profileName: string, token: string): Promise<ProfileKeySaved> {
  return call('keep_profile_key', { profileName, token })
}

export function applyProfileProviderKey(input: ApplyProfileProviderKeyInput): Promise<ProfileKeySaved> {
  return call('apply_profile_provider_key', { input })
}

export function openProfileEnvironmentSettings(): Promise<void> {
  return call('open_profile_environment_settings')
}

export function openCliProfileFile(profileName: string): Promise<void> {
  return call('open_cli_profile_file', { profileName })
}

export function reorderCliProfiles(input: ReorderCliProfilesInput): Promise<CliProfileList> {
  return call('reorder_cli_profiles', { input })
}

export function reorderProviders(
  input: ReorderProvidersInput,
): Promise<ProviderMutationOutcome> {
  return call('reorder_providers', { input })
}

export function getProviderApiKeysForManagement(
  providerId: string,
): Promise<ProviderApiKeyManagementState> {
  return call('get_provider_api_keys_for_management', { providerId })
}

export function createProvider(input: CreateProviderInput): Promise<ProviderMutationOutcome> {
  return call('create_provider', { input })
}

export function updateProvider(input: UpdateProviderInput): Promise<ProviderMutationOutcome> {
  return call('update_provider', { input })
}

export function saveProviderBaseUrls(
  input: SaveProviderBaseUrlsInput,
): Promise<ProviderMutationOutcome> {
  return call('save_provider_base_urls', { input })
}

export function selectProviderBaseUrl(
  input: SelectProviderBaseUrlInput,
): Promise<ProviderMutationOutcome> {
  return call('select_provider_base_url', { input })
}

export function saveProviderApiKeys(
  input: SaveProviderApiKeysInput,
): Promise<ProviderMutationOutcome> {
  return call('save_provider_api_keys', { input })
}

export function selectProviderApiKey(
  input: SelectProviderApiKeyInput,
): Promise<ProviderMutationOutcome> {
  return call('select_provider_api_key', { input })
}

export function updateProviderPreference(
  input: UpdateProviderPreferenceInput,
): Promise<ProviderMutationOutcome> {
  return call('update_provider_preference', { input })
}

export function updateProviderFast(
  input: UpdateProviderFastInput,
): Promise<ProviderMutationOutcome> {
  return call('update_provider_fast', { input })
}

export function deleteProvider(
  providerId: string,
  expectedFiles: FileSetFingerprint,
): Promise<ProviderMutationOutcome> {
  return call('delete_provider', { providerId, expectedFiles })
}

export function switchProvider(providerId: string): Promise<SwitchOutcome> {
  return call('switch_provider', { providerId })
}

export function importCurrentAuthKey(
  input: ImportCurrentApiKeyInput,
): Promise<ProviderMutationOutcome> {
  return call('import_current_auth_key', { input })
}

export function testProviderApi(
  providerId: string,
  requestId: string,
  useProxy: boolean,
): Promise<ProviderAvailabilityResult> {
  return call('test_provider_api', { providerId, requestId, useProxy })
}

export function testProviderCodexCompatibility(
  providerId: string,
  requestId: string,
  useProxy: boolean,
): Promise<ProviderAvailabilityResult> {
  return call('test_provider_codex_compatibility', { providerId, requestId, useProxy })
}

export function cancelProviderTest(requestId: string): Promise<boolean> {
  return call('cancel_provider_test', { requestId })
}

export function getSettings(): Promise<SettingsState> {
  return call('get_settings')
}

export function saveSettings(settings: Settings): Promise<SettingsState> {
  return call('save_settings', { settings })
}

export function setAutostart(enabled: boolean): Promise<SettingsState> {
  return call('set_autostart', { enabled })
}

export function openCodexDirectory(): Promise<void> {
  return call('open_codex_directory')
}

export function exitApplication(): Promise<void> {
  return call('exit_application')
}

export function listBackups(): Promise<BackupInventory> {
  return call('list_backups')
}

export function openBackupFile(directoryName: string, fileName: BackupFileName): Promise<void> {
  return call('open_backup_file', { directoryName, fileName })
}

export function restoreBackup(directoryName: string): Promise<ProviderMutationOutcome> {
  return call('restore_backup', { directoryName })
}

export function runCriticalSelfCheck(): Promise<HealthReport> {
  return call('run_critical_self_check')
}

export function runExtendedSelfCheck(): Promise<HealthReport> {
  return call('run_extended_self_check')
}

export function acknowledgeSelfCheckBaseline(): Promise<HealthReport> {
  return call('acknowledge_self_check_baseline')
}

export function getCurrentVersion(): Promise<string> {
  return getVersion()
}

export async function checkForUpdate(proxy?: string): Promise<UpdateSession | null> {
  let update
  try {
    update = await check(proxy ? { proxy } : undefined)
  } catch {
    throw new RelayCommandError('UPDATE_CHECK_FAILED', '检查更新失败，请稍后重试。')
  }
  if (!update) {
    return null
  }

  const date = update.date && !Number.isNaN(Date.parse(update.date)) ? update.date : null

  return {
    info: {
      currentVersion: update.currentVersion,
      version: update.version,
      date,
      notes: update.body ?? null,
    },
    async downloadAndInstall(onProgress) {
      let downloadedBytes = 0
      let totalBytes: number | null = null

      const report = () => {
        const progress: UpdateProgress = {
          downloadedBytes,
          totalBytes,
          percent: totalBytes === null ? null : (downloadedBytes / totalBytes) * 100,
        }
        onProgress(progress)
      }

      try {
        await update.downloadAndInstall((event: DownloadEvent) => {
          if (event.event === 'Started') {
            totalBytes = event.data.contentLength ?? null
            report()
            return
          }
          if (event.event === 'Progress') {
            downloadedBytes += event.data.chunkLength
            report()
            return
          }
          report()
        })
      } catch {
        throw new RelayCommandError(
          'UPDATE_INSTALL_FAILED',
          '下载或安装更新失败，请稍后重试。',
        )
      }
    },
    close: () => update.close(),
  }
}

export async function testUpdateProxy(proxy: string): Promise<void> {
  let update
  try {
    update = await check({ proxy, timeout: 5000 })
  } catch {
    throw new RelayCommandError(
      'PROXY_TEST_FAILED',
      '代理无法访问更新源，请检查代理是否正在运行。',
    )
  }
  await update?.close().catch(() => undefined)
}

export function onProvidersChanged(
  handler: (payload: ProviderListState) => void,
): Promise<UnlistenFn> {
  return subscribe(PROVIDERS_CHANGED_EVENT, handler)
}

export function onSelfCheckCompleted(
  handler: (payload: HealthReport) => void,
): Promise<UnlistenFn> {
  return subscribe(SELF_CHECK_COMPLETED_EVENT, handler)
}

export function onSettingsChanged(handler: (payload: SettingsState) => void): Promise<UnlistenFn> {
  return subscribe(SETTINGS_CHANGED_EVENT, handler)
}

export interface AppNotification {
  level: 'success' | 'error'
  message: string
}

export function onAppNotification(
  handler: (payload: AppNotification) => void,
): Promise<UnlistenFn> {
  return subscribe(APP_NOTIFICATION_EVENT, handler)
}
