<script setup lang="ts">
import { computed, onMounted, shallowRef } from 'vue'
import { ElButton, ElCard, ElEmpty, ElInput, ElTag } from 'element-plus'
import AppIcon from '../components/AppIcon.vue'
import AppNotification from '../components/AppNotification.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ConnectionCreateForm from '../components/connections/ConnectionCreateForm.vue'
import ProviderApiKeyManagerDialog from '../components/ProviderApiKeyManagerDialog.vue'
import ProviderBaseUrlManagerDialog from '../components/ProviderBaseUrlManagerDialog.vue'
import { useConnections } from '../composables/useConnections'
import { useProviderApiKeyManager } from '../composables/useProviderApiKeyManager'
import * as relay from '../services/tauri'
import type { ConnectionProfile, CreateConnectionInput } from '../types/connection'
import type { FileSetFingerprint, ProviderBaseUrlDraft } from '../types/provider'

interface ReferenceItem {
  scope: 'global' | 'cli'
  target: string
  label: string
}

const emit = defineEmits<{
  createCliProfiles: [connectionId: string]
}>()

const state = useConnections()
const creating = shallowRef(false)
const createAttempted = shallowRef(false)
const urlTarget = shallowRef<ConnectionProfile | null>(null)
const keyTarget = shallowRef<ConnectionProfile | null>(null)
const deleteTarget = shallowRef<ConnectionProfile | null>(null)
const renamed = shallowRef('')
const successMessage = shallowRef<string | null>(null)
const successMessageId = shallowRef(0)
let urlBaseline: FileSetFingerprint | null = null

const keyManager = useProviderApiKeyManager({
  client: {
    getProviderApiKeysForManagement: relay.getConnectionKeysForManagement,
    async saveProviderApiKeys(input) {
      await relay.saveConnectionApiKeys({
        connectionId: input.providerId,
        entries: input.entries,
        expectedFiles: input.expectedFiles,
      })
      return { providers: [], message: '档案 Key 已保存并同步全部明确引用。' }
    },
  },
  onSaved: async () => {
    await state.refresh()
  },
})

const busy = computed(() => state.busy.value || keyManager.busy.value || keyManager.loading.value)
const profiles = computed(() => state.catalog.value?.profiles ?? [])

function notifySuccess(message: string) {
  successMessage.value = message
  successMessageId.value += 1
}

onMounted(state.refresh)

function openCreate() {
  createAttempted.value = false
  creating.value = true
}

function closeCreate() {
  creating.value = false
  createAttempted.value = false
}

async function create(input: Omit<CreateConnectionInput, 'expectedFiles'>) {
  createAttempted.value = true
  if (await state.mutate((current) => relay.createConnectionProfile({ ...input, expectedFiles: current.fingerprints }))) {
    closeCreate()
    notifySuccess(`已创建连接档案「${input.name}」。`)
  }
  input.apiKey = ''
}

function openUrls(profile: ConnectionProfile) {
  urlTarget.value = profile
  renamed.value = profile.name
  urlBaseline = state.catalog.value?.fingerprints ?? null
}

async function saveUrls(entries: ProviderBaseUrlDraft[]) {
  const target = urlTarget.value
  if (
    target &&
    urlBaseline &&
    (await state.mutate(() =>
      relay.saveConnectionBaseUrls({
        connectionId: target.id,
        name: renamed.value,
        entries,
        expectedFiles: urlBaseline!,
      }),
    ))
  ) {
    urlTarget.value = null
    notifySuccess('档案地址与名称已保存并同步全部明确引用。')
  }
}

async function openKeys(profile: ConnectionProfile) {
  keyTarget.value = profile
  await keyManager.load(profile.id)
}

function closeKeys() {
  keyTarget.value = null
  keyManager.clear()
}

async function saveKeys() {
  const outcome = await keyManager.save()
  if (outcome) {
    closeKeys()
    notifySuccess(outcome.message)
  }
}

async function remove() {
  const target = deleteTarget.value
  if (target && (await state.mutate((current) => relay.deleteConnectionProfile(target.id, current.fingerprints)))) {
    deleteTarget.value = null
    notifySuccess(`已删除连接档案「${target.name}」。`)
  }
}

function references(id: string): ReferenceItem[] {
  const globalRefs = Object.entries(state.catalog.value?.globalBindings ?? {})
    .filter(([, binding]) => binding.connectionId === id)
    .map(([name]) => ({ scope: 'global' as const, target: name, label: `全局：${name}` }))
  const cliRefs = Object.entries(state.catalog.value?.cliBindings ?? {})
    .filter(([, binding]) => binding.connectionId === id)
    .map(([name]) => ({ scope: 'cli' as const, target: name, label: `CLI：${name}` }))
  return [...globalRefs, ...cliRefs]
}
</script>

<template>
  <main class="connections-view" aria-label="连接档案">
    <header class="page-header">
      <div class="page-heading">
        <div class="title-row">
          <h1>连接档案</h1>
          <span class="count-pill">{{ profiles.length }} 个档案</span>
        </div>
        <p class="page-subtitle">
          集中维护多个命名地址与 API Key，供「全局配置」和「CLI Profiles」按需引用。
        </p>
      </div>
      <div class="page-actions">
        <ElButton native-type="button" :loading="state.loading.value" :disabled="busy" @click="state.refresh">
          刷新
        </ElButton>
        <ElButton native-type="button" type="primary" :disabled="busy" @click="openCreate">
          <span class="button-inner">
            <AppIcon name="plus" :size="15" />
            <span>新建档案</span>
          </span>
        </ElButton>
      </div>
    </header>

    <p class="sync-notice">
      <strong>同步规则：</strong>保存共享地址或 Key 新值会自动同步全部明确引用；正在运行的终端需重启或刷新环境。被引用的档案与条目须先改选后才能删除。
    </p>

    <AppNotification :message="successMessage" :message-id="successMessageId" level="success" />
    <AppNotification :message="creating && createAttempted ? null : state.error.value" level="error" />

    <p v-if="state.loading.value && !profiles.length" class="loading-text" role="status">
      正在读取连接档案…
    </p>
    <ElEmpty
      v-else-if="state.catalog.value && !profiles.length"
      description="还没有连接档案。点击“新建档案”集中管理共享地址与密钥。"
      :image-size="64"
    />

    <div v-else class="connections-grid">
      <ElCard
        v-for="profile in profiles"
        :key="profile.id"
        class="connection-card"
        shadow="never"
      >
        <div class="card-head">
          <h2 class="card-title">{{ profile.name }}</h2>
          <div class="card-counts">
            <ElTag size="small" effect="plain" type="info">{{ profile.baseUrls.length }} 地址</ElTag>
            <ElTag size="small" effect="plain" type="info">{{ profile.apiKeys.length }} Key</ElTag>
          </div>
        </div>

        <div class="entry-preview">
          <div class="preview-row">
            <span class="preview-label">地址</span>
            <div class="chip-list">
              <span
                v-for="url in profile.baseUrls.slice(0, 3)"
                :key="url.id"
                class="entry-chip"
                :title="url.url"
              >
                {{ url.name }}
              </span>
              <span v-if="profile.baseUrls.length > 3" class="entry-chip entry-chip--more">
                +{{ profile.baseUrls.length - 3 }}
              </span>
            </div>
          </div>
          <div class="preview-row">
            <span class="preview-label">密钥</span>
            <div class="chip-list">
              <span
                v-for="key in profile.apiKeys.slice(0, 3)"
                :key="key.id"
                class="entry-chip"
              >
                {{ key.name }}
              </span>
              <span v-if="profile.apiKeys.length > 3" class="entry-chip entry-chip--more">
                +{{ profile.apiKeys.length - 3 }}
              </span>
            </div>
          </div>
        </div>

        <div class="reference-box">
          <span class="preview-label">
            {{ references(profile.id).length > 0 ? `被引用（${references(profile.id).length} 处）` : '引用状态' }}
          </span>
          <div v-if="references(profile.id).length > 0" class="ref-tags">
            <ElTag
              v-for="refItem in references(profile.id)"
              :key="`${refItem.scope}-${refItem.target}`"
              size="small"
              effect="plain"
              :type="refItem.scope === 'global' ? 'primary' : 'success'"
              class="ref-tag"
            >
              {{ refItem.label }}
            </ElTag>
          </div>
          <p v-else class="unref-text">暂未被全局配置或 CLI Profiles 引用，可安全删除。</p>
        </div>

        <div class="card-footer">
          <div class="actions">
            <ElButton
              size="small"
              type="primary"
              plain
              native-type="button"
              :disabled="busy || !profile.baseUrls.length || !profile.apiKeys.length"
              :aria-label="`从 ${profile.name} 创建 CLI Profiles`"
              @click="emit('createCliProfiles', profile.id)"
            >
              创建 CLI Profiles
            </ElButton>
            <ElButton size="small" native-type="button" :disabled="busy" @click="openUrls(profile)">
              管理地址与名称
            </ElButton>
            <ElButton size="small" native-type="button" :disabled="busy" @click="openKeys(profile)">
              管理与查看 Key
            </ElButton>
            <ElButton
              size="small"
              native-type="button"
              type="danger"
              plain
              :title="references(profile.id).length > 0 ? '该档案正在被引用，请先在对应全局配置或 CLI Profile 中改选后再删除' : '删除此连接档案'"
              :disabled="busy || references(profile.id).length > 0"
              @click="deleteTarget = profile"
            >
              删除档案
            </ElButton>
          </div>
          <p v-if="references(profile.id).length > 0" class="delete-hint">
            正被 {{ references(profile.id).length }} 处配置引用，请先改选后再删除。
          </p>
        </div>
      </ElCard>
    </div>

    <ConnectionCreateForm
      :open="creating"
      :busy="busy"
      :refreshing="state.loading.value"
      :error-message="createAttempted ? state.error.value : null"
      @create="create"
      @cancel="closeCreate"
      @refresh="state.refresh"
    />

    <ProviderBaseUrlManagerDialog
      :open="Boolean(urlTarget)"
      :provider-name="urlTarget?.name ?? ''"
      :entries="urlTarget?.baseUrls ?? []"
      :selected-base-url-id="null"
      :external-url="null"
      :busy="busy"
      @save="saveUrls"
      @close="urlTarget = null"
    >
      <template #before-fields>
        <label class="rename-field">
          <span>档案名称</span>
          <ElInput v-model="renamed" aria-label="档案新名称" :disabled="busy" />
        </label>
      </template>
    </ProviderBaseUrlManagerDialog>

    <ProviderApiKeyManagerDialog
      :open="Boolean(keyTarget)"
      :provider-name="keyTarget?.name ?? ''"
      :entries="keyManager.entries.value"
      :selected-api-key-id="null"
      :api-key-status="keyManager.apiKeyStatus.value"
      :loading="keyManager.loading.value"
      :busy="keyManager.busy.value"
      :error-message="keyManager.error.value?.message ?? null"
      @replace-entries="keyManager.replaceEntries"
      @save="saveKeys"
      @close="closeKeys"
    />

    <ConfirmDialog
      :open="Boolean(deleteTarget)"
      title="删除连接档案"
      :message="`确定删除连接档案「${deleteTarget?.name ?? ''}」吗？将移除其本地地址与密钥记录，不会吊销远端平台的 Key，操作前会自动创建备份。`"
      confirm-label="删除档案"
      :busy="busy"
      @confirm="remove"
      @cancel="deleteTarget = null"
    />
  </main>
</template>

<style scoped>
.connections-view {
  display: grid;
  grid-auto-rows: max-content;
  align-content: start;
  gap: 0.75rem;
  padding: 0.9rem 1.1rem;
  overflow-y: auto;
  min-width: 0;
}

.page-header,
.page-actions,
.title-row,
.card-head,
.card-counts,
.actions,
.button-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
}

.page-header,
.card-head {
  justify-content: space-between;
  align-items: start;
}

.page-heading {
  display: grid;
  gap: 0.2rem;
  min-width: 0;
}

h1,
h2,
p {
  margin: 0;
}

h1 {
  font-size: 1.2rem;
  font-weight: 700;
  color: var(--text-primary);
}

.count-pill {
  padding: 0.08rem 0.5rem;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--surface);
  font-size: 0.76rem;
  color: var(--text-secondary);
}

.page-subtitle {
  color: var(--text-secondary);
  font-size: 0.84rem;
}

.sync-notice {
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text-secondary);
  font-size: 0.8rem;
  line-height: 1.5;
}

.sync-notice strong {
  color: var(--text-primary);
}

.loading-text {
  color: var(--text-secondary);
  font-size: 0.86rem;
}

.connections-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(21rem, 1fr));
  grid-auto-rows: max-content;
  gap: 0.75rem;
  min-width: 0;
}

.connection-card {
  min-width: 0;
}

.connection-card :deep(.el-card__body) {
  display: grid;
  align-content: start;
  gap: 0.65rem;
  padding: 0.85rem 0.95rem;
}

.card-title {
  font-size: 0.96rem;
  font-weight: 650;
  color: var(--text-primary);
  line-height: 1.35;
  overflow-wrap: anywhere;
  min-width: 0;
  flex: 1 1 10rem;
}

.card-counts {
  flex-shrink: 0;
  gap: 0.3rem;
}

.entry-preview {
  display: grid;
  gap: 0.35rem;
  padding: 0.5rem 0.65rem;
  border-radius: var(--radius-md);
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
}

.preview-row {
  display: grid;
  grid-template-columns: 2.5rem minmax(0, 1fr);
  align-items: start;
  gap: 0.45rem;
}

.preview-label {
  font-size: 0.76rem;
  font-weight: 600;
  color: var(--text-tertiary);
  padding-top: 0.1rem;
}

.chip-list,
.ref-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 0.3rem;
  min-width: 0;
}

.entry-chip {
  max-width: 100%;
  padding: 0.08rem 0.42rem;
  border-radius: 4px;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text-primary);
  font-size: 0.76rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.entry-chip--more {
  color: var(--text-secondary);
  background: transparent;
}

.reference-box {
  display: grid;
  gap: 0.35rem;
  min-width: 0;
}

.ref-tag {
  height: auto;
  max-width: 100%;
  white-space: normal;
  overflow-wrap: anywhere;
  line-height: 1.35;
  padding-block: 0.15rem;
}

.unref-text,
.delete-hint {
  font-size: 0.77rem;
  color: var(--text-tertiary);
}

.card-footer {
  display: grid;
  gap: 0.35rem;
  padding-top: 0.35rem;
  border-top: 1px solid var(--border-subtle);
}

.actions {
  justify-content: flex-start;
  gap: 0.4rem;
}

.rename-field {
  display: grid;
  gap: 0.35rem;
  font-size: 0.85rem;
  font-weight: 600;
}

@media (max-width: 620px) {
  .connections-grid {
    grid-template-columns: 1fr;
  }
}
</style>
