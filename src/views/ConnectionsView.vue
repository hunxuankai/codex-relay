<script setup lang="ts">
import { computed, onMounted, shallowRef } from 'vue'
import { ElButton, ElCard, ElEmpty, ElInput, ElTag } from 'element-plus'
import AppIcon from '../components/AppIcon.vue'
import AppNotification from '../components/AppNotification.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ConnectionCreateForm from '../components/connections/ConnectionCreateForm.vue'
import ConnectionReferenceList, { type ConnectionReferenceListItem } from '../components/connections/ConnectionReferenceList.vue'
import ConnectionReferenceRepairDialog from '../components/connections/ConnectionReferenceRepairDialog.vue'
import ProviderApiKeyManagerDialog from '../components/ProviderApiKeyManagerDialog.vue'
import ProviderBaseUrlManagerDialog from '../components/ProviderBaseUrlManagerDialog.vue'
import { useConnections } from '../composables/useConnections'
import { useProviderApiKeyManager } from '../composables/useProviderApiKeyManager'
import * as relay from '../services/tauri'
import type { ConnectionList, ConnectionProfile, ConnectionReferenceState, CreateConnectionInput } from '../types/connection'
import { referenceStatusLabels } from '../utils/connectionReferences'
import type { FileSetFingerprint, ProviderBaseUrlDraft } from '../types/provider'

type ConnectionFilter = 'all' | 'attention' | 'unreferenced'

interface ConnectionCardViewModel {
  profile: ConnectionProfile
  references: ConnectionReferenceListItem[]
  attentionCount: number
}

const emit = defineEmits<{
  createCliProfiles: [connectionId: string]
  locateReference: [scope: 'global' | 'cli', target: string]
}>()

const state = useConnections()
const creating = shallowRef(false)
const createAttempted = shallowRef(false)
const urlTarget = shallowRef<ConnectionProfile | null>(null)
const keyTarget = shallowRef<ConnectionProfile | null>(null)
const deleteTarget = shallowRef<ConnectionProfile | null>(null)
const repairTarget = shallowRef<ConnectionReferenceState | null>(null)
const activeFilter = shallowRef<ConnectionFilter>('all')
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

const profileCards = computed<ConnectionCardViewModel[]>(() => {
  const catalog = state.catalog.value
  if (!catalog) return []
  const referenceIndex = new Map<string, ConnectionReferenceState>()
  for (const row of catalog.referenceStates ?? []) {
    referenceIndex.set(`${row.scope}:${row.target}`, row)
  }

  return catalog.profiles.map((profile) => {
    const globalRefs = Object.entries(catalog.globalBindings ?? {})
      .filter(([, binding]) => binding.connectionId === profile.id)
      .map(([target]) => ({ scope: 'global' as const, target }))
    const cliRefs = Object.entries(catalog.cliBindings ?? {})
      .filter(([, binding]) => binding.connectionId === profile.id)
      .map(([target]) => ({ scope: 'cli' as const, target }))

    const references: ConnectionReferenceListItem[] = [...globalRefs, ...cliRefs].map((item) => {
      const checked = referenceIndex.get(`${item.scope}:${item.target}`)
      const scopeLabel = item.scope === 'global' ? '全局' : 'CLI'
      const targetDisplay = checked?.targetName ? `${checked.targetName}（${item.target}）` : item.target
      const statusLabel = checked ? referenceStatusLabels[checked.status] : '暂无法核验'
      return {
        ...item,
        state: checked,
        label: `${scopeLabel}：${targetDisplay} · ${statusLabel}`,
      }
    })

    const attentionCount = references.filter(
      (item) => !item.state || item.state.status !== 'matched',
    ).length

    return { profile, references, attentionCount }
  })
})

const filterStats = computed(() => {
  const cards = profileCards.value
  const attentionProfiles = cards.filter((card) => card.attentionCount > 0).length
  const totalAttentionRefs = cards.reduce((sum, card) => sum + card.attentionCount, 0)
  const unreferencedProfiles = cards.filter((card) => card.references.length === 0).length
  return {
    total: cards.length,
    attentionProfiles,
    totalAttentionRefs,
    unreferencedProfiles,
  }
})

const visibleCards = computed(() => {
  if (activeFilter.value === 'attention') {
    return profileCards.value.filter((card) => card.attentionCount > 0)
  }
  if (activeFilter.value === 'unreferenced') {
    return profileCards.value.filter((card) => card.references.length === 0)
  }
  return profileCards.value
})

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

function repaired(catalog: ConnectionList) {
  repairTarget.value = null
  state.acceptSaved(catalog)
  notifySuccess('关联已处理，连接档案与其他入口已保留。')
}
</script>

<template>
  <main class="connections-view" aria-label="连接档案">
    <header class="page-header">
      <div class="page-heading">
        <div class="title-row">
          <h1>连接档案</h1>
          <span class="count-pill">{{ profiles.length }} 个档案</span>
          <ElTag
            v-if="filterStats.totalAttentionRefs > 0"
            disable-transitions
            type="warning"
            effect="plain"
            size="small"
            round
          >
            {{ filterStats.totalAttentionRefs }} 条关联需处理
          </ElTag>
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

    <div v-if="profiles.length > 0" class="connections-toolbar">
      <div class="filter-bar" role="group" aria-label="按关联状态筛选连接档案">
        <ElButton
          size="small"
          native-type="button"
          :type="activeFilter === 'all' ? 'primary' : undefined"
          :plain="activeFilter === 'all'"
          :aria-pressed="activeFilter === 'all'"
          aria-label="查看全部连接档案"
          @click="activeFilter = 'all'"
        >
          全部档案 ({{ filterStats.total }})
        </ElButton>
        <ElButton
          size="small"
          native-type="button"
          :type="activeFilter === 'attention' ? 'warning' : undefined"
          :plain="activeFilter === 'attention'"
          :aria-pressed="activeFilter === 'attention'"
          aria-label="仅查看存在需处理关联的档案"
          @click="activeFilter = 'attention'"
        >
          需处理 ({{ filterStats.attentionProfiles }})
        </ElButton>
        <ElButton
          size="small"
          native-type="button"
          :type="activeFilter === 'unreferenced' ? 'primary' : undefined"
          :plain="activeFilter === 'unreferenced'"
          :aria-pressed="activeFilter === 'unreferenced'"
          aria-label="仅查看暂未被引用的档案"
          @click="activeFilter = 'unreferenced'"
        >
          未被引用 ({{ filterStats.unreferencedProfiles }})
        </ElButton>
      </div>

      <p class="sync-notice">
        <strong>同步规则：</strong>保存共享地址或 Key 新值会自动同步全部明确引用；正在运行的终端需重启或刷新环境。
      </p>
    </div>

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
    <div v-else-if="profiles.length > 0 && visibleCards.length === 0" class="filter-empty">
      <p>当前筛选条件下没有匹配的连接档案。</p>
      <ElButton size="small" native-type="button" @click="activeFilter = 'all'">
        显示全部档案
      </ElButton>
    </div>

    <div v-else class="connections-grid">
      <ElCard
        v-for="card in visibleCards"
        :key="card.profile.id"
        class="connection-card"
        :class="{ 'connection-card--attention': card.attentionCount > 0 }"
        data-reference-owner
        tabindex="-1"
        :aria-label="`连接档案 ${card.profile.name}`"
        shadow="never"
      >
        <div class="card-head">
          <div class="card-title-group">
            <h2 class="card-title">{{ card.profile.name }}</h2>
          </div>
          <div class="card-counts">
            <ElTag v-if="card.attentionCount > 0" disable-transitions size="small" effect="plain" type="warning" round>
              需处理 {{ card.attentionCount }}
            </ElTag>
            <ElTag disable-transitions size="small" effect="plain" type="info">{{ card.profile.baseUrls.length }} 地址</ElTag>
            <ElTag disable-transitions size="small" effect="plain" type="info">{{ card.profile.apiKeys.length }} Key</ElTag>
          </div>
        </div>

        <div class="entry-preview">
          <div class="preview-row">
            <span class="preview-label">地址</span>
            <div class="chip-list">
              <span
                v-for="url in card.profile.baseUrls.slice(0, 3)"
                :key="url.id"
                class="entry-chip"
                :title="url.url"
              >
                {{ url.name }}
              </span>
              <span v-if="card.profile.baseUrls.length > 3" class="entry-chip entry-chip--more">
                +{{ card.profile.baseUrls.length - 3 }}
              </span>
            </div>
          </div>
          <div class="preview-row">
            <span class="preview-label">密钥</span>
            <div class="chip-list">
              <span
                v-for="key in card.profile.apiKeys.slice(0, 3)"
                :key="key.id"
                class="entry-chip"
              >
                {{ key.name }}
              </span>
              <span v-if="card.profile.apiKeys.length > 3" class="entry-chip entry-chip--more">
                +{{ card.profile.apiKeys.length - 3 }}
              </span>
            </div>
          </div>
        </div>

        <div class="reference-box">
          <div class="reference-box-head">
            <span class="preview-label">
              {{ card.references.length > 0 ? `已登记关联 ${card.references.length} · 需处理 ${card.attentionCount}` : '引用状态' }}
            </span>
          </div>
          <ConnectionReferenceList
            :items="card.references"
            :busy="busy"
            @locate="(scope, target) => emit('locateReference', scope, target)"
            @repair="repairTarget = $event"
          />
        </div>

        <div class="card-footer">
          <div class="actions">
            <ElButton
              size="small"
              type="primary"
              plain
              native-type="button"
              :disabled="busy || !card.profile.baseUrls.length || !card.profile.apiKeys.length"
              :aria-label="`从 ${card.profile.name} 创建 CLI Profiles`"
              @click="emit('createCliProfiles', card.profile.id)"
            >
              创建 CLI Profiles
            </ElButton>
            <ElButton size="small" native-type="button" :disabled="busy" @click="openUrls(card.profile)">
              管理地址与名称
            </ElButton>
            <ElButton size="small" native-type="button" :disabled="busy" @click="openKeys(card.profile)">
              管理与查看 Key
            </ElButton>
            <ElButton
              class="delete-archive-btn"
              size="small"
              native-type="button"
              type="danger"
              plain
              :title="card.references.length > 0 ? '该档案仍有登记关联，请先处理异常关联或在对应入口改选后再删除' : '删除此连接档案'"
              :disabled="busy || card.references.length > 0"
              @click="deleteTarget = card.profile"
            >
              删除档案
            </ElButton>
          </div>
          <p v-if="card.references.length > 0" class="delete-hint">
            仍有 {{ card.references.length }} 条登记，请先处理异常关联或在对应入口改选后再删除。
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

    <ConnectionReferenceRepairDialog :reference="repairTarget" :catalog="state.catalog.value" @close="repairTarget = null" @saved="repaired" />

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
  gap: 0.8rem;
  padding: 1rem 1.25rem;
  overflow-y: auto;
  min-width: 0;
}

.page-header,
.page-actions,
.title-row,
.card-head,
.card-counts,
.actions,
.button-inner,
.filter-bar {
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
  font-size: 1.22rem;
  font-weight: 700;
  letter-spacing: -0.01em;
  color: var(--text-primary);
}

.count-pill {
  padding: 0.08rem 0.55rem;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--surface);
  font-size: 0.76rem;
  font-weight: 550;
  color: var(--text-secondary);
}

.page-subtitle {
  color: var(--text-secondary);
  font-size: 0.84rem;
}

.connections-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.55rem 0.85rem;
  padding: 0.55rem 0.75rem;
  border-radius: var(--radius-lg);
  border: 1px solid var(--border);
  background: var(--surface);
}

.filter-bar {
  gap: 0.4rem;
}

.sync-notice {
  color: var(--text-secondary);
  font-size: 0.78rem;
  line-height: 1.45;
}

.sync-notice strong {
  color: var(--text-primary);
}

.loading-text {
  color: var(--text-secondary);
  font-size: 0.86rem;
}

.filter-empty {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.65rem;
  padding: 0.9rem 1rem;
  border-radius: var(--radius-lg);
  border: 1px dashed var(--border);
  background: var(--surface);
  color: var(--text-secondary);
  font-size: 0.85rem;
}

.connections-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(22rem, 1fr));
  grid-auto-rows: max-content;
  gap: 0.85rem;
  min-width: 0;
}

.connection-card {
  min-width: 0;
}

.connection-card:hover {
  border-color: var(--border-strong);
  box-shadow: var(--shadow-card-hover);
}

.connection-card--attention {
  border-left: 3px solid var(--warning);
}

.connection-card :deep(.el-card__body) {
  display: grid;
  align-content: start;
  gap: 0.7rem;
  padding: 0.9rem 1rem;
}

.card-title-group {
  flex: 1 1 10rem;
  min-width: 0;
}

.card-title {
  font-size: 0.98rem;
  font-weight: 650;
  color: var(--text-primary);
  line-height: 1.35;
  overflow-wrap: anywhere;
}

.card-counts {
  flex-shrink: 0;
  gap: 0.3rem;
}

.entry-preview {
  display: grid;
  gap: 0.38rem;
  padding: 0.55rem 0.68rem;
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

.chip-list {
  display: flex;
  flex-wrap: wrap;
  gap: 0.3rem;
  min-width: 0;
}

.entry-chip {
  max-width: 100%;
  padding: 0.08rem 0.45rem;
  border-radius: 5px;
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
  gap: 0.4rem;
  min-width: 0;
}

.reference-box-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.delete-hint {
  font-size: 0.76rem;
  color: var(--text-tertiary);
  line-height: 1.45;
}

.card-footer {
  display: grid;
  gap: 0.4rem;
  padding-top: 0.45rem;
  border-top: 1px solid var(--border-subtle);
}

.actions {
  justify-content: flex-start;
  gap: 0.4rem;
}

.actions :deep(.delete-archive-btn) {
  margin-left: auto;
}

.rename-field {
  display: grid;
  gap: 0.35rem;
  font-size: 0.85rem;
  font-weight: 600;
}

@media (max-width: 620px) {
  .connections-view {
    padding: 0.85rem 0.9rem;
  }

  .connections-grid {
    grid-template-columns: 1fr;
  }

  .actions :deep(.delete-archive-btn) {
    margin-left: 0;
  }
}
</style>
