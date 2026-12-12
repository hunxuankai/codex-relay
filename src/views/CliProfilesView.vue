<script setup lang="ts">
import { computed, onMounted, shallowRef, watch } from 'vue'
import { ElAlert, ElButton, ElEmpty } from 'element-plus'
import AppIcon from '../components/AppIcon.vue'
import AppNotification from '../components/AppNotification.vue'
import CliProfileList from '../components/CliProfileList.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ProfileKeyDialog from '../components/ProfileKeyDialog.vue'
import CliProfileCreateDialog from '../components/connections/CliProfileCreateDialog.vue'
import CliProfileModelDialog, { type CliModelCandidate } from '../components/connections/CliProfileModelDialog.vue'
import ConnectionBindingPanel from '../components/connections/ConnectionBindingPanel.vue'
import { useCliProfiles } from '../composables/useCliProfiles'
import { useConnections } from '../composables/useConnections'
import * as relay from '../services/tauri'
import type { CliProfile, CliProfileGroup } from '../types/cliProfile'
import type { CreateCliProfileEntry } from '../types/connection'

const props = withDefaults(
  defineProps<{
    initialCreateConnectionId?: string | null
    focusProfileName?: string | null
    networkProxyEnabled?: boolean
  }>(),
  {
    initialCreateConnectionId: null,
    focusProfileName: null,
    networkProxyEnabled: false,
  },
)

const emit = defineEmits<{
  consumedCreateConnection: []
}>()

const {
  inventory,
  edit,
  loading,
  busy,
  saving,
  readError,
  actionError,
  success,
  refresh,
  prepare,
  cancel,
  save,
  applyProviderKey,
  keepCurrentKey,
  changeAuthMode,
  copy,
  openWindowsSettings,
} = useCliProfiles()

const connections = useConnections()
const createOpen = shallowRef(false)
const createConnectionId = shallowRef<string | null>(null)
const createAttempted = shallowRef(false)
const deleteTarget = shallowRef<string | null>(null)
const modelDialogProfileName = shallowRef<string | null>(null)
const modelAttempted = shallowRef(false)
const localSuccess = shallowRef<{ message: string; id: number } | null>(null)
let localSuccessId = 0

const totalBusy = computed(() => busy.value || connections.busy.value)
const existingProfileNames = computed(() => inventory.value?.profiles.map((item) => item.name) ?? [])
const profileGroups = computed<CliProfileGroup[]>(() => {
  const profiles = inventory.value?.profiles ?? []
  const catalog = connections.catalog.value
  if (!catalog) {
    return profiles.length
      ? [{
          id: 'associations-unavailable',
          name: connections.loading.value ? '正在读取连接关联' : '连接关联暂不可用',
          kind: 'unavailable',
          profiles,
        }]
      : []
  }

  const connectionProfiles = new Map<string, CliProfile[]>()
  const connectionIds = new Set(catalog.profiles.map((connection) => connection.id))
  const unavailableProfiles: CliProfile[] = []
  const unlinkedProfiles: CliProfile[] = []
  for (const profile of profiles) {
    const binding = catalog.cliBindings[profile.name]
    if (!binding) {
      unlinkedProfiles.push(profile)
      continue
    }
    if (!connectionIds.has(binding.connectionId)) {
      unavailableProfiles.push(profile)
      continue
    }
    const grouped = connectionProfiles.get(binding.connectionId) ?? []
    grouped.push(profile)
    connectionProfiles.set(binding.connectionId, grouped)
  }

  const groups: CliProfileGroup[] = catalog.profiles.flatMap((connection) => {
    const members = connectionProfiles.get(connection.id)
    return members?.length
      ? [{ id: `connection:${connection.id}`, name: connection.name, kind: 'connection' as const, profiles: members }]
      : []
  })
  if (unavailableProfiles.length) {
    groups.push({ id: 'unavailable', name: '连接档案不可用', kind: 'unavailable', profiles: unavailableProfiles })
  }
  if (unlinkedProfiles.length) {
    groups.push({ id: 'unlinked', name: '未关联连接档案', kind: 'unlinked', profiles: unlinkedProfiles })
  }
  return groups
})
const modelDialogProfile = computed(() =>
  inventory.value?.profiles.find((profile) => profile.name === modelDialogProfileName.value) ?? null,
)
const modelDialogBinding = computed(() => {
  const name = modelDialogProfileName.value
  return name ? connections.catalog.value?.cliBindings[name] ?? null : null
})
const modelDialogCandidateScope = computed(() => {
  const profileName = modelDialogProfileName.value
  if (!profileName) return ''
  const binding = modelDialogBinding.value
  return binding
    ? `connectionKey:${binding.connectionId}:${binding.baseUrlId}:${binding.apiKeyId}`
    : `profile:${profileName}`
})
const modelDialogLinked = computed(() => {
  const catalog = connections.catalog.value
  const binding = modelDialogBinding.value
  if (!catalog || !binding || modelDialogProfile.value?.problem) return false
  const connection = catalog.profiles.find((item) => item.id === binding.connectionId)
  return Boolean(
    connection?.baseUrls.some((url) => url.id === binding.baseUrlId)
    && connection.apiKeys.some((key) => key.id === binding.apiKeyId),
  )
})
const modelDialogCandidates = computed<CliModelCandidate[]>(() => {
  const catalog = connections.catalog.value
  const profile = modelDialogProfile.value
  if (!catalog || !profile) return []
  const binding = modelDialogBinding.value
  const saved = catalog.modelOptions.find(({ target }) => {
    if (target.kind === 'profile') return !binding && target.profileName === profile.name
    return binding && target.connectionId === binding.connectionId
      && target.baseUrlId === binding.baseUrlId && target.apiKeyId === binding.apiKeyId
  })
  if (!saved) return []
  const manual = new Set(saved.manualModels)
  const fetched = new Set(saved.fetchedModels)
  const ids = new Set([...manual, ...fetched])
  if (profile.model) ids.delete(profile.model)
  return [...ids].sort((left, right) => left.localeCompare(right))
    .map((id) => ({ id, manual: manual.has(id), fetched: fetched.has(id) }))
})
const displayedSuccess = computed(() => {
  if (localSuccess.value && (!success.value || localSuccess.value.id >= success.value.id)) {
    return localSuccess.value
  }
  return success.value
})
const displayedError = computed(() =>
  actionError.value ?? (createOpen.value && createAttempted.value ? null : connections.error.value),
)

function notifyLocalSuccess(message: string) {
  localSuccessId = Math.max(localSuccessId, success.value?.id ?? 0) + 1
  localSuccess.value = { message, id: localSuccessId }
}

function openCreateDialog(connectionId: string | null = null) {
  createConnectionId.value = connectionId
  createAttempted.value = false
  createOpen.value = true
}

function closeCreateDialog() {
  if (connections.busy.value) return
  createOpen.value = false
  createConnectionId.value = null
  createAttempted.value = false
}

async function handleCreateSubmit(payload: {
  connectionId: string
  baseUrlId: string
  entries: CreateCliProfileEntry[]
}) {
  createAttempted.value = true
  const created = await connections.mutate((current) =>
    relay.createCliProfiles({
      connectionId: payload.connectionId,
      baseUrlId: payload.baseUrlId,
      entries: payload.entries,
      expectedFiles: current.fingerprints,
    }),
  )
  if (!created) return
  closeCreateDialog()
  await refresh()
  const names = payload.entries.map((item) => item.profileName).join('、')
  const hasEnv = payload.entries.some((item) => item.authMode === 'envKey')
  notifyLocalSuccess(
    hasEnv
      ? `已创建 ${payload.entries.length} 个 CLI Profile（${names}）。使用环境变量的入口需刷新终端环境后生效。`
      : `已创建 ${payload.entries.length} 个 CLI Profile（${names}），可在不同终端分别运行对应启动命令。`,
  )
}

function openModelDialog(profile: CliProfile) {
  if (totalBusy.value || !connections.catalog.value || !profile.command) return
  modelDialogProfileName.value = profile.name
  modelAttempted.value = false
}

function closeModelDialog() {
  if (connections.busy.value) return
  modelDialogProfileName.value = null
  modelAttempted.value = false
}

async function updateModelOption(modelId: string, action: 'add' | 'remove') {
  const profileName = modelDialogProfileName.value
  if (!profileName) return
  modelAttempted.value = true
  const saved = await connections.mutate((current) =>
    relay.updateCliProfileModelOptions({
      profileName,
      modelId,
      action,
      expectedFiles: current.fingerprints,
    }),
  )
  if (saved) notifyLocalSuccess(action === 'add' ? `已保存模型候选「${modelId}」。` : `已移除手动模型候选「${modelId}」。`)
}

async function fetchModelOptions(useProxy: boolean) {
  const profileName = modelDialogProfileName.value
  if (!profileName || !modelDialogLinked.value) return
  modelAttempted.value = true
  const fetched = await connections.mutate((current) =>
    relay.fetchCliProfileModels({
      profileName,
      useProxy: useProxy && props.networkProxyEnabled,
      expectedFiles: current.fingerprints,
    }),
  )
  if (fetched) notifyLocalSuccess('已更新模型候选。')
}

function requestDelete(profileName: string) {
  if (totalBusy.value) return
  modelDialogProfileName.value = null
  deleteTarget.value = profileName
}

async function confirmDelete() {
  const target = deleteTarget.value
  if (!target) return
  const deleted = await connections.mutate((current) =>
    relay.deleteCliProfile(target, current.fingerprints),
  )
  if (!deleted) {
    deleteTarget.value = null
    return
  }
  deleteTarget.value = null
  await refresh()
  notifyLocalSuccess(`已删除 Profile「${target}」（删除前已创建备份，可随时从备份恢复）。`)
}

function refreshAll() {
  void refresh()
  void connections.refresh()
}

watch(
  () => props.initialCreateConnectionId,
  (connectionId) => {
    if (!connectionId) return
    openCreateDialog(connectionId)
    emit('consumedCreateConnection')
  },
  { immediate: true },
)

onMounted(refreshAll)
</script>

<template>
  <main class="cli-profiles-view" aria-label="CLI Profiles">
    <header class="profiles-page-header">
      <div class="header-copy">
        <h1>CLI Profiles</h1>
        <p>管理独立 <code>*.config.toml</code> 启动配置、认证方式，不影响全局配置。</p>
      </div>
      <div class="profiles-page-actions">
        <ElButton
          size="small"
          type="primary"
          native-type="button"
          :disabled="totalBusy"
          @click="openCreateDialog()"
        >
          <span class="btn-inner">
            <AppIcon name="plus" :size="14" />
            <span>新建 CLI Profiles</span>
          </span>
        </ElButton>
        <ElButton size="small" native-type="button" aria-label="打开 Windows 环境变量" @click="openWindowsSettings">
          Windows 环境变量
        </ElButton>
        <ElButton size="small" native-type="button" :loading="loading" :disabled="totalBusy" @click="refreshAll">
          刷新
        </ElButton>
      </div>
    </header>

    <div class="toolbar-row">
      <div v-if="inventory" class="profile-location" :title="`扫描目录：${inventory.codexHome}`">
        <span class="loc-label">目录</span>
        <code class="mono loc-path">{{ inventory.codexHome }}</code>
      </div>
    </div>

    <AppNotification :message="displayedSuccess?.message ?? null" :message-id="displayedSuccess?.id" level="success" />
    <AppNotification :message="displayedError" level="error" />
    <AppNotification :message="readError" level="error" />

    <ElAlert
      v-if="inventory?.pendingWrite"
      title="有一次保存结果未确认，请核对 Windows 用户变量。Relay 不会自动还原旧值。"
      type="warning"
      :closable="false"
      show-icon
    />

    <section class="tab-panel" aria-label="Profile 扫描结果" :aria-busy="loading">
      <p class="profile-help">
        独立文件适用于 Codex CLI 0.134.0+，终端需使用同一 <code>CODEX_HOME</code>。可为同一供应商的多把 Key 分别新建独立 Profile，在不同终端同时运行 <code>codex -p &lt;name&gt;</code>。
      </p>

      <CliProfileList
        v-if="profileGroups.length"
        :groups="profileGroups"
        :focus-profile-name="focusProfileName"
        :model-options-ready="Boolean(connections.catalog.value)"
        :edit-blocked="totalBusy || Boolean(readError)"
        @copy="copy"
        @edit="prepare"
        @delete="requestDelete"
        @model="openModelDialog"
      >
        <template #connection="{ profile }">
          <ConnectionBindingPanel
            :target="profile.name"
            :auth-mode="profile.keyStatus?.authMode"
            compact
            :connections="connections"
            kind="cli"
            :disabled="totalBusy"
            @saved="refresh"
          />
        </template>
      </CliProfileList>
      <p v-else-if="loading" class="loading-text" role="status">正在扫描配置目录…</p>
      <div v-else-if="inventory && !readError" class="empty-wrap">
        <ElEmpty description="未找到独立的 *.config.toml Profile 文件。" :image-size="64" />
        <div class="empty-actions">
          <ElButton type="primary" native-type="button" :disabled="totalBusy" @click="openCreateDialog()">
            从连接档案批量新建 Profile
          </ElButton>
        </div>
      </div>
    </section>

    <CliProfileCreateDialog
      :open="createOpen"
      :profiles="connections.catalog.value?.profiles ?? []"
      :cli-bindings="connections.catalog.value?.cliBindings ?? {}"
      :existing-profile-names="existingProfileNames"
      :initial-connection-id="createConnectionId"
      :busy="connections.busy.value"
      :error-message="createAttempted ? connections.error.value : null"
      @submit="handleCreateSubmit"
      @cancel="closeCreateDialog"
    />

    <CliProfileModelDialog
      :open="Boolean(modelDialogProfileName)"
      :profile-name="modelDialogProfile?.name ?? ''"
      :candidate-scope="modelDialogCandidateScope"
      :command="modelDialogProfile?.command ?? null"
      :current-model="modelDialogProfile?.model ?? null"
      :model-source="modelDialogProfile?.modelSource ?? 'unavailable'"
      :candidates="modelDialogCandidates"
      :linked="modelDialogLinked"
      :network-proxy-enabled="props.networkProxyEnabled"
      :busy="connections.busy.value"
      :error-message="modelAttempted ? connections.error.value : null"
      @cancel="closeModelDialog"
      @add="(modelId) => updateModelOption(modelId, 'add')"
      @remove="(modelId) => updateModelOption(modelId, 'remove')"
      @fetch="fetchModelOptions"
      @copy="copy($event, 'command')"
    />

    <ConfirmDialog
      :open="Boolean(deleteTarget)"
      title="删除 CLI Profile"
      :message="`确认删除 Profile「${deleteTarget ?? ''}」（${deleteTarget ?? ''}.config.toml）及 Relay 中的关联记录？删除前将自动创建事务备份，可随时从「备份恢复」还原；不会删除连接档案中的 Key 或 Windows 环境变量。`"
      confirm-label="确认删除"
      tone="danger"
      :busy="connections.busy.value"
      @confirm="confirmDelete"
      @cancel="deleteTarget = null"
    />

    <ProfileKeyDialog
      :edit="edit"
      :saving="saving"
      :save="save"
      :apply-provider-key="applyProviderKey"
      :keep-current-key="keepCurrentKey"
      @change-mode="changeAuthMode"
      @cancel="cancel"
    />
  </main>
</template>

<style scoped>
.cli-profiles-view {
  display: grid;
  align-content: start;
  min-width: 0;
  min-height: 0;
  gap: 0.7rem;
  padding: 0.9rem 1.1rem;
  overflow-y: auto;
}

.profiles-page-header,
.profiles-page-actions,
.toolbar-row,
.profile-location {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem 0.65rem;
}

.profiles-page-header,
.toolbar-row {
  justify-content: space-between;
}

.header-copy {
  display: grid;
  gap: 0.15rem;
  min-width: 0;
}

.profiles-page-header h1,
.profiles-page-header p,
.profile-help,
.loading-text {
  margin: 0;
}

.profiles-page-header h1 {
  font-size: 1.2rem;
  font-weight: 700;
}

.profiles-page-header p,
.profile-help,
.loading-text {
  color: var(--text-secondary);
  font-size: 0.82rem;
  overflow-wrap: anywhere;
}

.profile-location {
  max-width: 100%;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 0.3rem 0.6rem;
  background: var(--surface);
  font-size: 0.78rem;
  color: var(--text-secondary);
}

.loc-label {
  color: var(--text-tertiary);
  flex-shrink: 0;
}

.loc-path {
  color: var(--text-primary);
  max-width: 18rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tab-panel {
  display: grid;
  gap: 0.65rem;
  min-width: 0;
}

.empty-wrap {
  display: grid;
  justify-items: center;
  gap: 0.5rem;
  padding: 1rem;
  border: 1px dashed var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.empty-actions,
.btn-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 0.4rem 0.55rem;
}
</style>
