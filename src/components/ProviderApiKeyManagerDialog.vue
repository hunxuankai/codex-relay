<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElDialog, ElInput } from 'element-plus'
import type {
  ProviderApiKeyDraft,
  ProviderApiKeyStatus,
} from '../types/provider'

const props = defineProps<{
  open: boolean
  providerName: string
  entries: readonly ProviderApiKeyDraft[]
  selectedApiKeyId: string | null
  apiKeyStatus: ProviderApiKeyStatus | null
  loading: boolean
  busy: boolean
  errorMessage: string | null
  successMessage?: string | null
}>()

const emit = defineEmits<{
  replaceEntries: [entries: ProviderApiKeyDraft[]]
  save: []
  close: []
}>()

const hidden = shallowRef(false)
const copyFeedback = shallowRef<{ text: string; isError: boolean } | null>(null)
const previousFocus = shallowRef<HTMLElement | null>(null)
const touchedIndices = shallowRef<Set<number>>(new Set())
const showAllErrors = shallowRef(false)
let copyTimer: ReturnType<typeof setTimeout> | null = null
let unmounted = false

function clearCopyTimer() {
  if (copyTimer !== null) {
    clearTimeout(copyTimer)
    copyTimer = null
  }
}

watch(
  () => props.open,
  async (open) => {
    hidden.value = false
    copyFeedback.value = null
    clearCopyTimer()
    touchedIndices.value = new Set()
    showAllErrors.value = false
    if (open) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      return
    }
    await nextTick()
    if (!unmounted && previousFocus.value?.isConnected) {
      previousFocus.value.focus()
    }
    previousFocus.value = null
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  unmounted = true
  clearCopyTimer()
  const target = previousFocus.value
  previousFocus.value = null
  if (props.open && target?.isConnected) {
    setTimeout(() => {
      if (target.isConnected) target.focus()
    }, 0)
  }
})

const errors = computed(() => {
  const next = props.entries.map(() => ({ name: '', apiKey: '' }))
  const nameCounts = new Map<string, number>()
  const keyCounts = new Map<string, number>()

  for (const entry of props.entries) {
    const name = entry.name.trim().toLocaleLowerCase()
    const apiKey = entry.apiKey.trim()
    if (name) nameCounts.set(name, (nameCounts.get(name) ?? 0) + 1)
    if (apiKey) keyCounts.set(apiKey, (keyCounts.get(apiKey) ?? 0) + 1)
  }

  props.entries.forEach((entry, index) => {
    const name = entry.name.trim()
    const apiKey = entry.apiKey.trim()
    if (!name) next[index]!.name = '密钥名称为必填项。'
    else if ((nameCounts.get(name.toLocaleLowerCase()) ?? 0) > 1) {
      next[index]!.name = '密钥名称不能重复。'
    }
    if (!apiKey) next[index]!.apiKey = 'API Key 为必填项。'
    else if ((keyCounts.get(apiKey) ?? 0) > 1) next[index]!.apiKey = 'API Key 不能重复。'
  })
  return next
})
const hasErrors = computed(() =>
  props.entries.length === 0 || errors.value.some((entry) => entry.name || entry.apiKey),
)

function shouldShowError(entry: ProviderApiKeyDraft, index: number): boolean {
  return Boolean(showAllErrors.value || entry.id !== null || touchedIndices.value.has(index))
}

function markTouched(index: number) {
  const next = new Set(touchedIndices.value)
  next.add(index)
  touchedIndices.value = next
}

function replaceEntry(index: number, field: 'name' | 'apiKey', value: string) {
  markTouched(index)
  emit('replaceEntries', props.entries.map((entry, entryIndex) =>
    entryIndex === index ? { ...entry, [field]: value } : { ...entry },
  ))
}

function addEntry() {
  emit('replaceEntries', [
    ...props.entries.map((entry) => ({ ...entry })),
    { id: null, name: '', apiKey: '' },
  ])
}

function canDelete(entry: ProviderApiKeyDraft) {
  return props.entries.length > 1 && entry.id !== props.selectedApiKeyId
}

function deleteDisabledReason(entry: ProviderApiKeyDraft): string | undefined {
  if (props.busy) return '操作进行中'
  if (props.entries.length <= 1) return '至少需要保留 1 把受管密钥'
  if (entry.id === props.selectedApiKeyId) return '当前正在使用该密钥，请先切换后再删除'
  return undefined
}

function removeEntry(index: number) {
  const entry = props.entries[index]
  if (!entry || !canDelete(entry)) return
  emit('replaceEntries', props.entries
    .filter((_, entryIndex) => entryIndex !== index)
    .map((item) => ({ ...item })))
}

async function copyEntry(entry: ProviderApiKeyDraft) {
  clearCopyTimer()
  copyFeedback.value = null
  try {
    await navigator.clipboard.writeText(entry.apiKey)
    copyFeedback.value = { text: `${entry.name.trim() || 'API Key'}已复制。`, isError: false }
  } catch {
    copyFeedback.value = { text: '复制失败，请重试。', isError: true }
  }
  copyTimer = setTimeout(() => {
    copyTimer = null
    copyFeedback.value = null
  }, 2500)
}

function save() {
  showAllErrors.value = true
  if (!props.loading && !props.busy && !hasErrors.value) emit('save')
}

function handleModelValue(value: boolean) {
  if (!value && props.open && !props.busy) emit('close')
}
</script>

<template>
  <ElDialog
    class="provider-manager-dialog"
    :model-value="open"
    :title="`管理与查看 ${providerName} 的 API Key`"
    width="min(48rem, calc(100vw - 2rem))"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @update:model-value="handleModelValue"
  >
    <div class="dialog-content">
      <div class="viewer-toolbar">
        <p>打开管理器即显示全部密钥；关闭后会立即清空本次前端查看状态。</p>
        <ElButton
          size="small"
          native-type="button"
          :aria-label="hidden ? '显示全部 API Key' : '隐藏全部 API Key'"
          :disabled="loading"
          @click="hidden = !hidden"
        >
          {{ hidden ? '显示全部' : '隐藏全部' }}
        </ElButton>
      </div>

      <p v-if="apiKeyStatus === 'external'" class="external-message" role="note">
        当前 auth.json 使用外部密钥；保存本列表不会自动认领该值，请使用命名导入入口。
      </p>
      <p v-if="errorMessage" class="field-error" role="alert">{{ errorMessage }}</p>
      <p v-if="successMessage" class="copy-message" role="status">{{ successMessage }}</p>
      <p
        v-if="copyFeedback"
        :class="copyFeedback.isError ? 'field-error' : 'copy-message'"
        :role="copyFeedback.isError ? 'alert' : 'status'"
      >
        {{ copyFeedback.text }}
      </p>
      <p v-if="loading" class="loading-message" role="status">正在读取密钥…</p>

      <ol v-else class="draft-list">
        <li v-for="(entry, index) in entries" :key="entry.id ?? `new-${index}`" class="draft-row">
          <label class="field">
            <span>密钥名称</span>
            <ElInput
              :model-value="entry.name"
              :name="`api-key-name-${index}`"
              placeholder="例如：主用密钥"
              :disabled="busy"
              :aria-invalid="shouldShowError(entry, index) && errors[index]?.name ? 'true' : undefined"
              autocomplete="off"
              @input="replaceEntry(index, 'name', String($event))"
              @blur="markTouched(index)"
            />
            <span v-if="shouldShowError(entry, index) && errors[index]?.name" class="field-error" role="alert">
              {{ errors[index]?.name }}
            </span>
          </label>
          <label class="field key-field">
            <span>API Key</span>
            <ElInput
              :model-value="entry.apiKey"
              :name="`api-key-value-${index}`"
              :type="hidden ? 'password' : 'text'"
              placeholder="输入 API Key"
              :disabled="busy"
              :aria-invalid="shouldShowError(entry, index) && errors[index]?.apiKey ? 'true' : undefined"
              autocomplete="off"
              spellcheck="false"
              @input="replaceEntry(index, 'apiKey', String($event))"
              @blur="markTouched(index)"
            />
            <span v-if="shouldShowError(entry, index) && errors[index]?.apiKey" class="field-error" role="alert">
              {{ errors[index]?.apiKey }}
            </span>
          </label>
          <div class="row-actions">
            <span v-if="entry.id === selectedApiKeyId" class="current-badge">当前</span>
            <ElButton
              size="small"
              native-type="button"
              :aria-label="`复制 ${entry.name.trim() || index + 1}`"
              :disabled="busy || !entry.apiKey"
              @click="copyEntry(entry)"
            >
              复制
            </ElButton>
            <ElButton
              type="danger"
              plain
              size="small"
              native-type="button"
              :aria-label="`删除密钥 ${entry.name.trim() || index + 1}`"
              :title="deleteDisabledReason(entry)"
              :disabled="busy || !canDelete(entry)"
              @click="removeEntry(index)"
            >
              删除
            </ElButton>
          </div>
        </li>
      </ol>

      <ElButton
        class="add-entry-button"
        native-type="button"
        aria-label="新增 API Key"
        :disabled="loading || busy"
        @click="addEntry"
      >
        + 新增密钥
      </ElButton>
    </div>

    <template #footer>
      <div class="dialog-actions">
        <ElButton
          native-type="button"
          aria-label="关闭 API Key 管理器"
          :disabled="busy"
          @click="emit('close')"
        >
          取消
        </ElButton>
        <ElButton
          type="primary"
          native-type="button"
          aria-label="保存 API Key 列表"
          :title="hasErrors ? '请先补全并修正标红项后再保存' : undefined"
          :loading="busy"
          :disabled="loading || hasErrors"
          @click="save"
        >
          保存
        </ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
.dialog-content,
.field,
.draft-list {
  display: grid;
  gap: 0.7rem;
}

.viewer-toolbar,
.row-actions,
.dialog-actions {
  display: flex;
  align-items: center;
  gap: 0.45rem;
}

.viewer-toolbar {
  justify-content: space-between;
  padding: 0.5rem 0.7rem;
  border-radius: var(--radius-md);
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
  font-size: 0.83rem;
  color: var(--text-secondary);
}

.viewer-toolbar p,
.external-message,
.copy-message,
.loading-message {
  margin: 0;
}

.draft-list {
  max-height: min(52vh, 28rem);
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}

.draft-row {
  display: grid;
  grid-template-columns: minmax(9rem, 0.65fr) minmax(15rem, 1.4fr) auto;
  gap: 0.7rem;
  align-items: start;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 0.7rem;
  background: var(--surface-muted);
}

.field {
  gap: 0.3rem;
  font-size: 0.84rem;
  font-weight: 600;
}

.field-error {
  color: var(--danger);
  font-size: 0.8rem;
  font-weight: 400;
}

.copy-message {
  color: var(--success);
  font-size: 0.84rem;
  font-weight: 500;
}

.external-message {
  padding: 0.5rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--warning-border);
  background: var(--warning-soft);
  color: var(--warning);
  font-size: 0.83rem;
}

.row-actions {
  align-self: end;
}

.dialog-actions {
  justify-content: flex-end;
}

.add-entry-button {
  justify-self: start;
}

.current-badge {
  padding: 0.1rem 0.4rem;
  border-radius: 4px;
  color: var(--accent-strong);
  background: var(--accent-soft);
  font-size: 0.75rem;
  font-weight: 650;
}

@media (max-width: 720px) {
  .draft-row {
    grid-template-columns: 1fr;
  }

  .row-actions,
  .viewer-toolbar {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
