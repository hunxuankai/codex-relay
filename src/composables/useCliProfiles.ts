import { computed, onScopeDispose, readonly, shallowRef } from 'vue'
import * as relay from '../services/tauri'
import type {
  CliProfile,
  CliProfileList,
  ProfileAuthMode,
  ProfileKeyEdit,
  ProfileKeySaved,
} from '../types/cliProfile'
import type { FileSetFingerprint } from '../types/provider'

function messageFor(error: unknown, fallback: string) {
  return error instanceof relay.RelayCommandError ? error.message : fallback
}

export function useCliProfiles() {
  const inventory = shallowRef<CliProfileList | null>(null)
  const edit = shallowRef<ProfileKeyEdit | null>(null)
  const loading = shallowRef(false)
  const action = shallowRef<'prepare' | 'save' | 'open' | 'reorder' | null>(null)
  const readError = shallowRef<string | null>(null)
  const actionError = shallowRef<string | null>(null)
  const success = shallowRef<{ message: string; id: number } | null>(null)
  const busy = computed(() => loading.value || action.value !== null || edit.value !== null)
  const saving = computed(() => action.value !== null)
  let active = true
  let messageId = 0
  let editSequence = 0

  onScopeDispose(() => {
    active = false
    editSequence++
    edit.value = null
  })

  function showSuccess(message: string) {
    actionError.value = null
    success.value = { message, id: ++messageId }
  }

  function showError(error: unknown, fallback: string) {
    success.value = null
    actionError.value = messageFor(error, fallback)
  }

  async function refresh() {
    if (!active || busy.value) return
    loading.value = true
    readError.value = null
    try {
      const next = await relay.listCliProfiles()
      if (active) inventory.value = next
    } catch (error) {
      if (active) readError.value = messageFor(error, '无法读取 CLI Profiles。请刷新后重试。')
    } finally {
      if (active) loading.value = false
    }
  }

  async function prepare(profileName: string, authMode?: ProfileAuthMode) {
    if (!active || loading.value || action.value || readError.value || (edit.value && !authMode)) return
    const request = ++editSequence
    action.value = 'prepare'
    actionError.value = null
    success.value = null
    try {
      const next = authMode ? await relay.prepareProfileKeyEdit(profileName, authMode) : await relay.prepareProfileKeyEdit(profileName)
      if (active && request === editSequence) edit.value = next
    } catch (error) {
      if (active && request === editSequence) showError(error, '无法打开 Key 设置。请刷新后重试。')
    } finally {
      if (active && request === editSequence) action.value = null
    }
    if (!edit.value) await refresh()
  }

  function cancel() {
    if (!saving.value) { editSequence++; edit.value = null }
  }

  function changeAuthMode(mode: ProfileAuthMode) {
    if (edit.value && mode !== edit.value.authMode) return prepare(edit.value.profileName, mode)
  }

  async function runSave(request: (target: ProfileKeyEdit) => Promise<ProfileKeySaved>) {
    const target = edit.value
    if (!active || !target || saving.value) return
    action.value = 'save'
    try {
      const outcome = await request(target)
      if (active) {
        showSuccess(outcome.authMode === 'bearerToken'
          ? '已保存到 Profile 配置。在原终端重新启动 Codex 即可读取新 Token。'
          : outcome.windowsNotified
          ? '已保存到 Windows 用户环境变量。请从已刷新的终端环境重新启动 Codex。'
          : '已保存到 Windows 用户环境变量，但未确认系统刷新通知。请完全退出终端后重新打开。')
      }
    } catch (error) {
      if (active) showError(error, '无法确认保存结果。请刷新后核对 Profile 认证配置或备份。')
    } finally {
      if (active) {
        edit.value = null
        action.value = null
      }
    }
    await refresh()
  }

  function save(newKey: string) {
    return runSave(({ profileName, token }) => {
      const pending = relay.saveProfileKey({ profileName, token, newKey })
      newKey = ''
      return pending
    })
  }

  function applyProviderKey(apiKeyId: string) {
    return runSave(({ profileName, token }) => relay.applyProfileProviderKey({ profileName, token, apiKeyId }))
  }

  function keepCurrentKey() {
    return runSave(({ profileName, token }) => relay.keepProfileKey(profileName, token))
  }

  async function copy(value: string, kind: 'command' | 'variable') {
    if (!active) return
    try {
      await navigator.clipboard.writeText(value)
      if (active) showSuccess(kind === 'command' ? '启动命令已复制。' : '变量名已复制。')
    } catch (error) {
      if (active) showError(error, '无法访问剪贴板。可直接选中页面上的文字复制。')
    }
  }

  async function openWindowsSettings() {
    try {
      await relay.openProfileEnvironmentSettings()
    } catch (error) {
      if (active) showError(error, '可在 Windows 开始菜单搜索「编辑帐户的环境变量」。')
    }
  }

  async function openProfileFile(profileName: string) {
    if (!active || busy.value || readError.value) return
    action.value = 'open'
    actionError.value = null
    try {
      await relay.openCliProfileFile(profileName)
    } catch (error) {
      if (active) showError(error, '无法使用记事本打开 CLI Profile 配置文件。')
    } finally {
      if (active) action.value = null
    }
  }

  async function reorderProfiles(
    profileNames: readonly string[],
    expectedFilesOverride?: FileSetFingerprint,
  ): Promise<boolean> {
    if (!active || busy.value || readError.value || !inventory.value) return false
    const previous = inventory.value
    const expectedFiles = expectedFilesOverride ?? previous.fingerprints
    if (!expectedFiles) return false
    const sortable = previous.profiles.filter((profile) => profile.command !== null)
    const unsortable = previous.profiles.filter((profile) => profile.command === null)
    const byName = new Map(sortable.map((profile) => [profile.name, profile]))
    if (profileNames.length !== byName.size || new Set(profileNames).size !== byName.size) {
      return false
    }
    const nextSortable: CliProfile[] = []
    for (const name of profileNames) {
      const item = byName.get(name)
      if (!item) return false
      nextSortable.push(item)
    }

    action.value = 'reorder'
    actionError.value = null
    success.value = null
    inventory.value = {
      ...previous,
      profiles: [...nextSortable, ...unsortable],
    }
    try {
      const next = await relay.reorderCliProfiles({
        profileNames: [...profileNames],
        expectedFiles,
      })
      if (active) {
        inventory.value = next
        showSuccess('CLI Profiles 顺序已保存。')
      }
      return active
    } catch (error) {
      if (active) {
        inventory.value = previous
        showError(error, 'CLI Profiles 顺序未保存，请刷新后重试。')
      }
      return false
    } finally {
      if (active) action.value = null
    }
  }

  async function reorderGroups(
    groupOrder: readonly string[],
    expectedFilesOverride?: FileSetFingerprint,
  ): Promise<boolean> {
    if (!active || busy.value || readError.value || !inventory.value) return false
    const previous = inventory.value
    const expectedFiles = expectedFilesOverride ?? previous.fingerprints
    if (!expectedFiles || groupOrder.length < 2 || new Set(groupOrder).size !== groupOrder.length) {
      return false
    }

    action.value = 'reorder'
    actionError.value = null
    success.value = null
    inventory.value = {
      ...previous,
      groupOrder: [...groupOrder],
    }
    try {
      const next = await relay.reorderCliProfiles({
        groupOrder: [...groupOrder],
        expectedFiles,
      })
      if (active) {
        inventory.value = next
        showSuccess('CLI Profile 分组顺序已保存。')
      }
      return active
    } catch (error) {
      if (active) {
        inventory.value = previous
        showError(error, 'CLI Profile 分组顺序未保存，请刷新后重试。')
      }
      return false
    } finally {
      if (active) action.value = null
    }
  }

  return {
    inventory: readonly(inventory),
    edit: readonly(edit),
    loading: readonly(loading),
    busy,
    saving,
    readError: readonly(readError),
    actionError: readonly(actionError),
    success: readonly(success),
    refresh,
    prepare,
    cancel,
    save,
    applyProviderKey,
    keepCurrentKey,
    changeAuthMode,
    copy,
    openWindowsSettings,
    openProfileFile,
    reorderProfiles,
    reorderGroups,
  }
}
