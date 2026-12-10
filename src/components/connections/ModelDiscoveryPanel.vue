<script setup lang="ts">
import { computed, onMounted, shallowRef, watch } from 'vue'
import { ElButton, ElCheckbox, ElOption, ElSelect, ElTag } from 'element-plus'
import ModelGroupCard from './ModelGroupCard.vue'
import SavedModelGroupCard from './SavedModelGroupCard.vue'
import { useConnections } from '../../composables/useConnections'
import { useModelGroups } from '../../composables/useModelGroups'
import type { ModelGroupChoice, ModelResultStatus, ProfileNameStatus } from '../../types/modelGroups'
import { PROFILE_NAME_PATTERN, suggestCliProfileName } from '../../utils/cliProfileNaming'

const props = withDefaults(
  defineProps<{
    networkProxyEnabled?: boolean
    existingProfileNames?: readonly string[]
  }>(),
  {
    networkProxyEnabled: false,
    existingProfileNames: () => [],
  },
)
const emit = defineEmits<{ applied: []; refresh: [] }>()

const sources = useConnections()
const groups = useModelGroups()
const connectionId = shallowRef('')
const urlId = shallowRef('')
const useProxy = shallowRef(false)
const drafts = shallowRef<Record<string, ModelGroupChoice[]>>({})

const profile = computed(() =>
  sources.catalog.value?.profiles.find((item) => item.id === connectionId.value),
)
const locked = computed(() => groups.busy.value || Boolean(groups.batch.value?.running))
const choices = computed(
  () =>
    groups.batch.value?.groups.flatMap((group) => drafts.value[group.id] ?? []) ?? [],
)
const nameStatuses = computed<Record<string, ProfileNameStatus[]>>(() => {
  const savedExact = new Set(groups.saved.value.map((item) => item.profileName))
  const savedLower = new Map<string, string>()
  for (const item of groups.saved.value) {
    savedLower.set(item.profileName.toLowerCase(), item.profileName)
  }
  const existingLower = new Set(props.existingProfileNames.map((name) => name.toLowerCase()))
  const batchCounts = new Map<string, number>()
  for (const choice of choices.value) {
    const key = choice.profileName.toLowerCase()
    if (key) batchCounts.set(key, (batchCounts.get(key) ?? 0) + 1)
  }
  const result: Record<string, ProfileNameStatus[]> = {}
  for (const group of groups.batch.value?.groups ?? []) {
    const groupDrafts = drafts.value[group.id] ?? []
    result[group.id] = groupDrafts.map((choice): ProfileNameStatus => {
      const name = choice.profileName
      if (!name) return { kind: 'empty' }
      if (!PROFILE_NAME_PATTERN.test(name)) return { kind: 'invalid' }
      const lower = name.toLowerCase()
      if ((batchCounts.get(lower) ?? 0) > 1) return { kind: 'duplicate' }
      if (savedExact.has(name)) return { kind: 'managed' }
      const matchedName = savedLower.get(lower)
      if (matchedName) return { kind: 'caseMismatch', matchedName }
      if (existingLower.has(lower)) return { kind: 'unmanaged' }
      return { kind: 'new' }
    })
  }
  return result
})
const applyDisabledReason = computed(() => {
  if (locked.value) return '正在执行模型获取或应用操作'
  if (groups.batch.value?.stale) return '本次结果已过期，请重新获取'
  if (!choices.value.length) return '本次没有可应用的模型组'
  for (const group of groups.batch.value?.groups ?? []) {
    const groupDrafts = drafts.value[group.id] ?? []
    const statuses = nameStatuses.value[group.id] ?? []
    const seenKeys = new Set<string>()
    for (let index = 0; index < groupDrafts.length; index += 1) {
      const choice = groupDrafts[index]!
      const status = statuses[index]
      if (!choice.profileName) return '请为每个模型组填写 Profile 名称'
      if (status?.kind === 'invalid') return `Profile「${choice.profileName}」名称格式不合法，仅支持字母、数字、- 和 _`
      if (status?.kind === 'duplicate') return `Profile「${choice.profileName}」与本批次其他分组重名，请修改后再应用`
      if (status?.kind === 'caseMismatch') {
        return `Profile「${choice.profileName}」与已有受管分组「${status.matchedName}」仅大小写不同，请改用原名称或新名称`
      }
      if (status?.kind === 'unmanaged') {
        return `Profile「${choice.profileName}」在配置目录中已有非模型分组受管文件，请改名后再应用`
      }
      if (status?.kind === 'managed' && !choice.reuseExisting) {
        return `Profile「${choice.profileName}」是已有受管模型分组，请勾选该组的“确认更新已有受管 Profile”或改名`
      }
      if (!choice.keyId || !choice.model) return '请为每个模型组选择 Key 和初始模型'
      if (seenKeys.has(choice.keyId)) {
        return `同一模型组内不能重复选择同一把 Key，请为每项选择不同 Key`
      }
      seenKeys.add(choice.keyId)
    }
  }
  return undefined
})
const canApply = computed(() => !applyDisabledReason.value)
const fetchDisabledReason = computed(() => {
  if (locked.value) return '正在执行模型获取或应用操作'
  if (!connectionId.value) return '请先选择连接档案'
  if (!urlId.value) return '请选择本次获取使用的 Base URL'
  if (!profile.value?.apiKeys.length) return '所选档案没有可用的 API Key'
  return undefined
})
const labels: Record<ModelResultStatus, string> = {
  pending: '等待获取',
  running: '正在获取',
  success: '获取成功',
  failed: '获取失败',
  cancelled: '已取消',
}

watch(
  () => props.networkProxyEnabled,
  (enabled) => {
    if (!enabled) useProxy.value = false
  },
)
watch(connectionId, () => {
  urlId.value = ''
  drafts.value = {}
  groups.clear()
})
watch(urlId, () => {
  drafts.value = {}
  groups.clear()
})
watch(profile, (value) => {
  if (!value || !value.baseUrls.some((url) => url.id === urlId.value)) urlId.value = ''
})
watch(
  () => groups.batch.value,
  (batch) => {
    if (!batch || batch.running || batch.stale) return
    const next: Record<string, ModelGroupChoice[]> = {}
    for (const group of batch.groups) {
      const matched = groups.saved.value.find(
        (saved) =>
          saved.connectionId === batch.connectionId &&
          saved.baseUrlId === batch.baseUrlId &&
          JSON.stringify(saved.models) === JSON.stringify(group.models),
      )
      next[group.id] = drafts.value[group.id] ?? [
        {
          groupId: group.id,
          profileName:
            matched?.profileName ??
            `relay-${batch.connectionId.slice(0, 6)}-${batch.baseUrlId.slice(0, 6)}-${group.id.slice(0, 8)}`,
          keyId: '',
          model: '',
          reuseExisting: false,
          authMode: matched?.authMode ?? 'bearerToken',
        },
      ]
    }
    drafts.value = next
  },
)

function updateGroupDrafts(groupId: string, nextDrafts: ModelGroupChoice[]) {
  drafts.value = { ...drafts.value, [groupId]: nextDrafts }
}

function expandGroupKeys(groupId: string) {
  const batch = groups.batch.value
  const group = batch?.groups.find((item) => item.id === groupId)
  if (!batch || !group) return
  const existingRows = drafts.value[groupId] ?? []
  const baseModel = existingRows.find((row) => row.model)?.model || group.models[0] || ''
  const baseAuthMode = existingRows[0]?.authMode ?? 'bearerToken'
  const usedLower = new Set<string>(props.existingProfileNames.map((name) => name.toLowerCase()))
  for (const [otherGroupId, rows] of Object.entries(drafts.value)) {
    if (otherGroupId === groupId) continue
    for (const row of rows) {
      if (row.profileName) usedLower.add(row.profileName.toLowerCase())
    }
  }
  const connName = profile.value?.name ?? batch.connectionId
  const keyMap = new Map((profile.value?.apiKeys ?? []).map((key) => [key.id, key.name]))
  const cliBindings = sources.catalog.value?.cliBindings ?? {}
  const expanded: ModelGroupChoice[] = group.keyIds.map((keyId, index) => {
    const existingForKey = existingRows.find((row) => row.keyId === keyId)
    if (existingForKey) {
      if (existingForKey.profileName) usedLower.add(existingForKey.profileName.toLowerCase())
      return {
        ...existingForKey,
        model: existingForKey.model || baseModel,
      }
    }
    const savedForKey = groups.saved.value.find(
      (saved) =>
        saved.connectionId === batch.connectionId &&
        saved.baseUrlId === batch.baseUrlId &&
        JSON.stringify(saved.models) === JSON.stringify(group.models) &&
        cliBindings[saved.profileName]?.apiKeyId === keyId,
    )
    const suggestedName = savedForKey
      ? savedForKey.profileName
      : suggestCliProfileName(connName, batch.connectionId, keyMap.get(keyId) ?? `k${index + 1}`, index, usedLower)
    if (savedForKey) usedLower.add(savedForKey.profileName.toLowerCase())
    return {
      groupId,
      profileName: suggestedName,
      keyId,
      model: savedForKey?.initialModel && group.models.includes(savedForKey.initialModel)
        ? savedForKey.initialModel
        : baseModel,
      reuseExisting: false,
      authMode: savedForKey?.authMode ?? baseAuthMode,
    }
  })
  drafts.value = { ...drafts.value, [groupId]: expanded }
}

function collapseGroupSingle(groupId: string) {
  const current = drafts.value[groupId]
  if (!current?.length) return
  drafts.value = { ...drafts.value, [groupId]: [current[0]!] }
}

function start(retry = false) {
  if (!connectionId.value || !urlId.value) return
  void groups.start({
    connectionId: connectionId.value,
    baseUrlId: urlId.value,
    useProxy: useProxy.value,
    ...(retry && groups.batch.value ? { retryBatchId: groups.batch.value.id } : {}),
  })
}

async function apply() {
  if (!canApply.value) return
  const payload: ModelGroupChoice[] = []
  for (const group of groups.batch.value?.groups ?? []) {
    const groupDrafts = drafts.value[group.id] ?? []
    const statuses = nameStatuses.value[group.id] ?? []
    for (let index = 0; index < groupDrafts.length; index += 1) {
      const choice = groupDrafts[index]!
      payload.push({
        ...choice,
        reuseExisting: statuses[index]?.kind === 'managed' ? choice.reuseExisting : false,
      })
    }
  }
  if (await groups.apply(payload)) {
    drafts.value = {}
    emit('applied')
  }
}

async function refresh() {
  emit('refresh')
  await sources.refresh()
  await groups.refreshSaved()
}

onMounted(refresh)
</script>

<template>
  <section class="model-discovery" aria-label="模型分组与启动命令">
    <header class="discovery-header">
      <div class="discovery-heading">
        <h2>模型分组与启动命令</h2>
        <p class="help">
          手选一个地址获取档案中全部 Key 的 <code>/models</code> 列表，按相同模型集合自动归组，预览后批量生成原生 Profile。
        </p>
      </div>
      <ElButton size="small" native-type="button" :disabled="locked" @click="refresh">
        刷新档案与已应用分组
      </ElButton>
    </header>

    <div class="discovery-fields" :aria-busy="sources.loading.value">
      <label class="field">
        <span>连接档案</span>
        <ElSelect
          v-model="connectionId"
          aria-label="选择获取模型的连接档案"
          placeholder="选择连接档案"
          :disabled="locked"
        >
          <ElOption
            v-for="item in sources.catalog.value?.profiles ?? []"
            :key="item.id"
            :value="item.id"
            :label="item.name"
          />
        </ElSelect>
      </label>
      <label class="field">
        <span>本次 Base URL</span>
        <ElSelect
          v-model="urlId"
          aria-label="选择获取模型的地址"
          :placeholder="profile ? '选择本次获取地址' : '请先选择档案'"
          :disabled="locked || !profile"
        >
          <ElOption
            v-for="url in profile?.baseUrls ?? []"
            :key="url.id"
            :value="url.id"
            :label="`${url.name} · ${url.url}`"
          />
        </ElSelect>
      </label>
      <ElButton
        native-type="button"
        type="primary"
        :title="fetchDisabledReason"
        :disabled="locked || !connectionId || !urlId || !profile?.apiKeys.length"
        @click="start(false)"
      >
        获取所有 Key 的模型
      </ElButton>
    </div>

    <div class="proxy-row">
      <ElCheckbox v-model="useProxy" :disabled="locked || !networkProxyEnabled">
        使用已保存的 Relay 网络代理
      </ElCheckbox>
      <span v-if="!networkProxyEnabled" class="proxy-hint">（当前未在设置页启用网络代理）</span>
    </div>

    <p v-if="sources.error.value || groups.error.value" class="error-banner" role="alert">
      {{ groups.error.value ?? sources.error.value }}
    </p>
    <p v-if="groups.message.value" class="status-banner" role="status">
      {{ groups.message.value }}
    </p>

    <template v-if="groups.batch.value">
      <div class="batch-toolbar">
        <span class="batch-progress">
          已完成 {{ groups.batch.value.results.filter((row) => row.status !== 'pending' && row.status !== 'running').length }} /
          {{ groups.batch.value.results.length }} 把 Key
        </span>
        <ElButton
          v-if="groups.batch.value.running"
          size="small"
          native-type="button"
          :loading="groups.cancelling.value"
          :disabled="groups.cancelling.value"
          @click="groups.cancel"
        >
          取消获取
        </ElButton>
        <ElButton
          v-else-if="!groups.batch.value.stale && groups.batch.value.results.some((row) => row.status === 'failed' || row.status === 'cancelled')"
          size="small"
          native-type="button"
          :disabled="locked"
          @click="start(true)"
        >
          重试失败或取消项
        </ElButton>
      </div>

      <p v-if="groups.batch.value.stale" class="error-banner" role="alert">
        地址、Key 或配置状态已变化，本次结果已过期，请重新获取。
      </p>

      <ul class="key-results">
        <li v-for="row in groups.batch.value.results" :key="row.keyId">
          <strong>{{ row.keyName }}</strong>
          <ElTag
            size="small"
            effect="plain"
            :type="row.status === 'failed' ? 'danger' : row.status === 'success' ? 'success' : 'info'"
          >
            {{ labels[row.status] }}
          </ElTag>
          <span class="key-result-msg">{{ row.status === 'success' ? `${row.models.length} 个模型` : row.message }}</span>
        </li>
      </ul>

      <template v-if="!groups.batch.value.running && !groups.batch.value.stale">
        <template v-for="group in groups.batch.value.groups" :key="group.id">
          <ModelGroupCard
            v-if="drafts[group.id]?.length"
            :group-id="group.id"
            :models="group.models"
            :keys="profile?.apiKeys.filter((key) => group.keyIds.includes(key.id)) ?? []"
            :drafts="drafts[group.id]!"
            :name-statuses="nameStatuses[group.id]"
            :busy="groups.busy.value"
            @change="updateGroupDrafts"
            @expand-keys="expandGroupKeys"
            @collapse-single="collapseGroupSingle"
          />
        </template>
        <p v-if="!groups.batch.value.groups.length" class="help">
          本次没有可应用的非空模型组。成功空列表与失败项均保留在上方。
        </p>
        <div v-else class="apply-bar">
          <div class="apply-summary">
            <p class="help">为各组手选 Key、初始模型和 Profile 名称后统一应用；分组变化不会自动删除旧文件。</p>
            <p v-if="!canApply && applyDisabledReason && !locked" class="apply-blocker" role="status">
              {{ applyDisabledReason }}
            </p>
          </div>
          <ElButton
            native-type="button"
            type="primary"
            :title="applyDisabledReason"
            :loading="groups.busy.value"
            :disabled="!canApply"
            @click="apply"
          >
            应用分组
          </ElButton>
        </div>
      </template>
    </template>

    <section v-if="groups.saved.value.length" class="saved-groups" aria-label="已应用的模型分组">
      <h3 class="saved-section-title">已应用分组（{{ groups.saved.value.length }}）</h3>
      <div class="saved-grid">
        <SavedModelGroupCard
          v-for="group in groups.saved.value"
          :key="group.profileName"
          :group="group"
          @copy="groups.copy"
        />
      </div>
    </section>
  </section>
</template>

<style scoped>
.model-discovery,
.saved-groups {
  display: grid;
  gap: 0.7rem;
  min-width: 0;
}

.model-discovery {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 0.9rem 1rem;
  background: var(--surface);
}

.discovery-header,
.batch-toolbar,
.key-results li,
.proxy-row,
.apply-bar {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: center;
}

.discovery-header,
.apply-bar {
  justify-content: space-between;
  align-items: start;
}

.discovery-heading {
  display: grid;
  gap: 0.15rem;
  min-width: 0;
  flex: 1 1 16rem;
}

h2,
h3,
p {
  margin: 0;
}

h2 {
  font-size: 0.98rem;
  font-weight: 650;
}

.saved-section-title {
  font-size: 0.9rem;
  font-weight: 650;
  color: var(--text-primary);
}

.help,
.proxy-hint,
.key-result-msg {
  color: var(--text-secondary);
  font-size: 0.8rem;
  overflow-wrap: anywhere;
}

.apply-summary {
  display: grid;
  gap: 0.25rem;
  flex: 1 1 16rem;
  min-width: 0;
}

.apply-blocker {
  color: var(--warning);
  font-size: 0.8rem;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.discovery-fields {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.6fr) auto;
  gap: 0.6rem;
  align-items: end;
}

.field {
  display: grid;
  gap: 0.25rem;
  min-width: 0;
  font-size: 0.8rem;
  font-weight: 600;
  color: var(--text-secondary);
}

.error-banner {
  padding: 0.5rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 0.82rem;
}

.status-banner {
  padding: 0.5rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--success-border);
  background: var(--success-soft);
  color: var(--success);
  font-size: 0.82rem;
}

.batch-progress {
  font-size: 0.84rem;
  font-weight: 600;
}

.key-results {
  display: grid;
  gap: 0.35rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.key-results li {
  padding: 0.4rem 0.6rem;
  border-radius: var(--radius-sm);
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
  font-size: 0.82rem;
}

.saved-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(21rem, 1fr));
  grid-auto-rows: max-content;
  gap: 0.65rem;
}

@media (max-width: 700px) {
  .discovery-fields {
    grid-template-columns: minmax(0, 1fr);
  }

  .saved-grid {
    grid-template-columns: 1fr;
  }
}
</style>
