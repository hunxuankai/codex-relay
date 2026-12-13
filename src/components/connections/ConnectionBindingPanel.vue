<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElDialog, ElOption, ElSelect, ElTag } from 'element-plus'
import { useConnections } from '../../composables/useConnections'
import * as relay from '../../services/tauri'
import type { ProfileAuthMode } from '../../types/cliProfile'
import AppIcon from '../AppIcon.vue'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'
import ConnectionReferenceRepairDialog from './ConnectionReferenceRepairDialog.vue'
import type { ConnectionReferenceState } from '../../types/connection'
import { referenceReason, referenceStatusLabels } from '../../utils/connectionReferences'

type ConnectionsController = ReturnType<typeof useConnections>

const props = defineProps<{
  target: string
  kind: 'global' | 'cli'
  disabled?: boolean
  authMode?: ProfileAuthMode
  compact?: boolean
  connections?: ConnectionsController
}>()
const emit = defineEmits<{ saved: [] }>()

const ownsConnections = !props.connections
const state = props.connections ?? useConnections()

const dialogOpen = shallowRef(false)
const repairTarget = shallowRef<ConnectionReferenceState | null>(null)
const connectionId = shallowRef('')
const urlId = shallowRef('')
const keyId = shallowRef('')
const dirty = shallowRef(false)
const saveAttempted = shallowRef(false)
const authMode = shallowRef<ProfileAuthMode>(props.authMode ?? 'bearerToken')
const previousFocus = shallowRef<HTMLElement | null>(null)
let unmounted = false

const savedBinding = computed(() => {
  const catalog = state.catalog.value
  return props.kind === 'global'
    ? catalog?.globalBindings[props.target]
    : catalog?.cliBindings[props.target]
})

const checkedReference = computed(() => state.catalog.value?.referenceStates?.find(item => item.scope === props.kind && item.target === props.target))
const needsAttention = computed(() => Boolean(savedBinding.value && (!checkedReference.value || checkedReference.value.status !== 'matched')))
const referenceLabel = computed(() => checkedReference.value ? referenceStatusLabels[checkedReference.value.status] : '暂无法核验')

const associationStatus = computed<'linked' | 'unlinked' | 'loading' | 'error' | 'unavailable'>(() => {
  const catalog = state.catalog.value
  if (!catalog) {
    if (state.loading.value) return 'loading'
    return state.error.value ? 'error' : 'unavailable'
  }
  const binding = savedBinding.value
  if (!binding) return 'unlinked'
  return catalog.profiles.some((profile) => profile.id === binding.connectionId) ? 'linked' : 'unavailable'
})

const effectiveSavedAuthMode = computed<ProfileAuthMode>(
  () => props.authMode ?? savedBinding.value?.authMode ?? 'bearerToken',
)

const savedSummary = computed(() => {
  const binding = savedBinding.value
  const catalog = state.catalog.value
  if (!binding || !catalog) return null
  const profile = catalog.profiles.find((item) => item.id === binding.connectionId)
  if (!profile) return null
  const url = profile.baseUrls.find((item) => item.id === binding.baseUrlId)
  const key = profile.apiKeys.find((item) => item.id === binding.apiKeyId)
  return {
    profileName: profile.name,
    urlName: url?.name ?? '未匹配地址',
    keyName: key?.name ?? '未匹配 Key',
    authModeLabel: effectiveSavedAuthMode.value === 'envKey' ? '环境变量' : '配置内 Token',
  }
})

const associationSummaryText = computed(() => {
  switch (associationStatus.value) {
    case 'loading': return '正在读取关联…'
    case 'error': return props.compact ? '关联信息读取失败' : '读取关联信息失败，请重试'
    case 'unavailable': return props.compact ? '关联档案不可用' : '关联的连接档案不可用'
    default: return props.compact ? '未关联' : '暂未关联连接档案'
  }
})

const associationAction = computed(() => {
  if (savedSummary.value) return { verb: '修改', label: '修改关联' }
  switch (associationStatus.value) {
    case 'loading': return { verb: '关联', label: '读取中' }
    case 'error': return { verb: '重试读取', label: '重试读取' }
    case 'unavailable': return { verb: '重新关联', label: '重新关联' }
    default: return { verb: '关联', label: '关联档案' }
  }
})

const selected = computed(() =>
  state.catalog.value?.profiles.find((profile) => profile.id === connectionId.value),
)
const validSelection = computed(() =>
  Boolean(
    selected.value?.baseUrls.some((item) => item.id === urlId.value) &&
    selected.value?.apiKeys.some((item) => item.id === keyId.value),
  ),
)
const saveDisabledReason = computed(() => {
  if (props.disabled || state.busy.value) return '操作进行中'
  if (!connectionId.value) return '请先选择连接档案'
  if (!urlId.value || !keyId.value) return '请同时选择地址和 Key'
  return undefined
})

function syncDraftFromSaved() {
  const binding = savedBinding.value
  const catalog = state.catalog.value
  authMode.value = props.authMode ?? binding?.authMode ?? 'bearerToken'
  const profile = binding && catalog?.profiles.find((item) => item.id === binding.connectionId)
  if (binding && profile) {
    connectionId.value = binding.connectionId
    urlId.value = profile.baseUrls.some((item) => item.id === binding.baseUrlId) ? binding.baseUrlId : ''
    keyId.value = profile.apiKeys.some((item) => item.id === binding.apiKeyId) ? binding.apiKeyId : ''
  } else {
    connectionId.value = ''
    urlId.value = ''
    keyId.value = ''
  }
}

watch(
  () => [props.target, props.kind],
  async () => {
    dialogOpen.value = false
    repairTarget.value = null
    dirty.value = false
    saveAttempted.value = false
    syncDraftFromSaved()
    if (ownsConnections) await state.refresh()
  },
  { immediate: true },
)

// 扫描结果描述当前配置；关联记录仅作回退，后台刷新不得覆盖编辑草稿。
watch([() => state.catalog.value, () => props.authMode], () => {
  if (dirty.value) return
  syncDraftFromSaved()
})

watch(dialogOpen, async (open, wasOpen) => {
  if (open) {
    if (!wasOpen) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
    }
    return
  }
  await nextTick()
  if (!unmounted && previousFocus.value?.isConnected) {
    previousFocus.value.focus()
  }
  previousFocus.value = null
})

function openDialog() {
  if (props.disabled || state.busy.value) return
  dirty.value = false
  saveAttempted.value = false
  syncDraftFromSaved()
  dialogOpen.value = true
  if (!state.catalog.value && !state.loading.value) {
    void state.refresh()
  }
}

function closeDialog() {
  if (state.busy.value) return
  dialogOpen.value = false
  dirty.value = false
  saveAttempted.value = false
  syncDraftFromSaved()
}

function handleModelValue(value: boolean) {
  if (!value && dialogOpen.value && !state.busy.value) closeDialog()
}

function changeConnection() {
  urlId.value = ''
  keyId.value = ''
  dirty.value = true
}

async function save() {
  if (props.disabled || state.busy.value || !validSelection.value) return
  saveAttempted.value = true
  const result = await state.mutate((current) =>
    (props.kind === 'global' ? relay.bindGlobalConnection : relay.bindCliConnection)({
      target: props.target,
      connectionId: connectionId.value,
      baseUrlId: urlId.value,
      apiKeyId: keyId.value,
      ...(props.kind === 'cli' ? { authMode: authMode.value } : {}),
      expectedFiles: current.fingerprints,
    }),
  )
  if (result) {
    dirty.value = false
    saveAttempted.value = false
    dialogOpen.value = false
    emit('saved')
  }
}

onBeforeUnmount(() => {
  unmounted = true
  previousFocus.value = null
})
</script>

<template>
  <section
    class="binding-panel"
    data-reference-owner
    tabindex="-1"
    :class="{
      'binding-panel--compact': compact,
      'binding-panel--attention': needsAttention,
    }"
    :aria-label="`${target} 的连接档案关联`"
  >
    <div class="binding-summary">
      <div v-if="!compact" class="binding-summary-head">
        <h3>
          <AppIcon name="link" :size="14" />
          <span>连接档案</span>
        </h3>
        <ElTag v-if="needsAttention" disable-transitions type="warning" effect="plain" size="small" round>{{ referenceLabel }}</ElTag>
        <ElTag v-else-if="savedSummary" disable-transitions type="success" effect="plain" size="small" round>已关联</ElTag>
        <ElTag v-else-if="associationStatus === 'unavailable'" disable-transitions type="warning" effect="plain" size="small" round>关联失效</ElTag>
        <ElTag v-else-if="associationStatus === 'loading'" disable-transitions type="info" effect="plain" size="small" round>读取中</ElTag>
        <ElTag v-else-if="associationStatus === 'error'" disable-transitions type="danger" effect="plain" size="small" round>读取失败</ElTag>
        <ElTag v-else disable-transitions type="info" effect="plain" size="small" round>未关联</ElTag>
      </div>
      <div v-else-if="needsAttention" class="binding-compact-alert">
        <ElTag disable-transitions type="warning" effect="plain" size="small" round>{{ referenceLabel }}</ElTag>
      </div>
      <p v-if="savedSummary" class="binding-summary-text">
        <span v-if="!compact" class="summary-segment summary-segment--primary">{{ savedSummary.profileName }}</span>
        <span v-if="!compact" class="sep">/</span>
        <span class="summary-segment">{{ savedSummary.urlName }}</span>
        <span class="sep">/</span>
        <span class="summary-segment">{{ savedSummary.keyName }}</span>
        <template v-if="kind === 'cli'">
          <span class="sep">·</span>
          <span class="summary-segment">{{ savedSummary.authModeLabel }}</span>
        </template>
      </p>
      <p v-else class="binding-summary-empty">{{ associationSummaryText }}</p>
      <p v-if="needsAttention && checkedReference?.reasons.length" class="attention-reason">
        {{ checkedReference.reasons.map(referenceReason).join(' ') }}
      </p>
    </div>

    <ElButton
      v-if="needsAttention && checkedReference && ['missingTarget', 'modified'].includes(checkedReference.status)"
      type="warning"
      plain
      native-type="button"
      size="small"
      :disabled="disabled || state.busy.value"
      :aria-label="`处理 ${target} 的连接档案关联`"
      @click="repairTarget = checkedReference"
    >
      处理关联
    </ElButton>
    <ElButton
      v-else-if="needsAttention"
      type="warning"
      plain
      native-type="button"
      size="small"
      :disabled="disabled || state.busy.value || state.loading.value"
      @click="state.refresh"
    >
      刷新核对
    </ElButton>
    <ElButton
      v-else
      native-type="button"
      size="small"
      :aria-label="`${associationAction.verb} ${target} 的连接档案`"
      :disabled="disabled || state.busy.value || associationStatus === 'loading'"
      @click="openDialog"
    >
      {{ associationAction.label }}
    </ElButton>


    <ElDialog
      class="connection-binding-dialog"
      :model-value="dialogOpen"
      :title="`关联连接档案 · ${target}`"
      width="min(34rem, calc(100vw - 2rem))"
      top="min(8vh, 3rem)"
      :close-on-click-modal="false"
      :close-on-press-escape="!state.busy.value"
      :show-close="!state.busy.value"
      destroy-on-close
      @update:model-value="handleModelValue"
    >
      <div v-if="dialogOpen" class="binding-dialog-body">
        <div v-if="saveAttempted && state.error.value" class="binding-error" role="alert">
          <span>{{ state.error.value }}</span>
          <ElButton
            size="small"
            native-type="button"
            aria-label="刷新关联基线"
            :loading="state.loading.value"
            :disabled="disabled || state.busy.value || state.loading.value"
            @click="state.refresh"
          >
            刷新基线
          </ElButton>
        </div>

        <div class="binding-selectors" :class="{ 'binding-selectors--cli': kind === 'cli' }">
          <label class="binding-field">
            <span>连接档案</span>
            <ElSelect
              v-model="connectionId"
              aria-label="选择连接档案"
              placeholder="选择连接档案"
              :disabled="disabled || state.busy.value"
              @change="changeConnection"
            >
              <ElOption
                v-for="profile in state.catalog.value?.profiles ?? []"
                :key="profile.id"
                :value="profile.id"
                :label="profile.name"
              />
            </ElSelect>
          </label>
          <label class="binding-field">
            <span>Base URL</span>
            <ElSelect
              v-model="urlId"
              aria-label="选择关联地址"
              :placeholder="selected ? '选择地址' : '请先选择档案'"
              :disabled="disabled || state.busy.value || !selected"
              @change="dirty = true"
            >
              <ElOption
                v-for="url in selected?.baseUrls ?? []"
                :key="url.id"
                :value="url.id"
                :label="`${url.name} · ${url.url}`"
              />
            </ElSelect>
          </label>
          <label class="binding-field">
            <span>Key</span>
            <ElSelect
              v-model="keyId"
              aria-label="选择关联 Key"
              :placeholder="selected ? '选择 Key' : '请先选择档案'"
              :disabled="disabled || state.busy.value || !selected"
              @change="dirty = true"
            >
              <ElOption
                v-for="key in selected?.apiKeys ?? []"
                :key="key.id"
                :value="key.id"
                :label="key.name"
              />
            </ElSelect>
          </label>
          <label v-if="kind === 'cli'" class="binding-field">
            <span>认证方式</span>
            <ProfileAuthModeSelect
              v-model="authMode"
              label="选择关联认证方式"
              :disabled="disabled || state.busy.value"
              @update:model-value="dirty = true"
            />
          </label>
        </div>

        <p class="help">
          共享同步：修改档案中的地址或 Key 新值时，会同步更新全部明确引用该条目的配置；各入口的选择相互独立。
        </p>
        <p v-if="kind === 'cli'" class="help">
          {{
            authMode === 'bearerToken'
              ? 'Token 以明文写入当前 Profile 及其事务备份；在原终端重新启动 Codex 后生效。'
              : 'Key 写入当前 Profile 的专用用户环境变量，保存后需刷新终端环境再启动 Codex。'
          }}切换方式保留旧变量。
        </p>
      </div>

      <template #footer>
        <div class="binding-dialog-actions">
          <ElButton native-type="button" :disabled="state.busy.value" @click="closeDialog">取消</ElButton>
          <ElButton
            native-type="button"
            type="primary"
            :title="saveDisabledReason"
            :loading="state.busy.value"
            :disabled="disabled || state.busy.value || !validSelection"
            @click="save"
          >
            保存关联
          </ElButton>
        </div>
      </template>
    </ElDialog>
    <ConnectionReferenceRepairDialog :reference="repairTarget" :catalog="state.catalog.value" @close="repairTarget = null" @saved="catalog => { state.acceptSaved(catalog); repairTarget = null; emit('saved') }" />
  </section>
</template>

<style scoped>
.binding-panel {
  display: flex;
  flex-wrap: nowrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem 0.75rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 0.65rem 0.85rem;
  background: var(--surface);
  min-width: 0;
  transition: border-color var(--transition-fast), background-color var(--transition-fast);
}

.binding-panel > :deep(.el-button) {
  flex-shrink: 0;
}

.binding-panel--compact {
  align-items: center;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  padding: 0.42rem 0.6rem;
  background: var(--surface);
}

.binding-panel--attention {
  border-color: var(--warning-border);
  background: var(--warning-soft);
}

.binding-summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem 0.55rem;
  min-width: 0;
  flex: 1 1 auto;
}

.binding-summary-head,
.binding-compact-alert {
  display: inline-flex;
  align-items: center;
  gap: 0.4rem;
  flex-shrink: 0;
}

h3,
p {
  margin: 0;
}

h3 {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  font-size: 0.86rem;
  font-weight: 650;
  color: var(--text-primary);
}

.binding-summary-text {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.25rem;
  font-size: 0.81rem;
  color: var(--text-secondary);
  overflow-wrap: anywhere;
}

.summary-segment--primary {
  font-weight: 600;
  color: var(--text-primary);
}

.binding-summary-empty {
  font-size: 0.8rem;
  color: var(--text-secondary);
}

.attention-reason {
  flex-basis: 100%;
  font-size: 0.77rem;
  color: var(--warning);
  line-height: 1.45;
}

.sep {
  color: var(--text-tertiary);
}

.binding-dialog-body {
  display: grid;
  gap: 0.75rem;
}

.binding-selectors {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.65rem 0.75rem;
}

.binding-field {
  display: grid;
  gap: 0.25rem;
  min-width: 0;
  font-size: 0.83rem;
  font-weight: 600;
  color: var(--text-primary);
}

.binding-error {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem 0.75rem;
  border: 1px solid var(--danger-border);
  border-radius: var(--radius-md);
  padding: 0.55rem 0.75rem;
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 0.82rem;
}

.help {
  color: var(--text-secondary);
  font-size: 0.8rem;
  line-height: 1.5;
}

.binding-dialog-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.5rem;
}

@media (max-width: 620px) {
  .binding-panel {
    flex-wrap: wrap;
  }

  .binding-selectors {
    grid-template-columns: 1fr;
  }
}
</style>
