<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElDialog, ElInput } from 'element-plus'
import type { ProviderBaseUrlDraft, ProviderBaseUrlSummary } from '../types/provider'

interface DraftRow extends ProviderBaseUrlDraft {
  draftId: string
  touched?: boolean
}

const props = defineProps<{
  open: boolean
  providerName: string
  entries: readonly ProviderBaseUrlSummary[]
  selectedBaseUrlId: string | null
  externalUrl: string | null
  busy: boolean
}>()

const emit = defineEmits<{
  save: [entries: ProviderBaseUrlDraft[]]
  close: []
}>()

const drafts = shallowRef<DraftRow[]>([])
const showAllErrors = shallowRef(false)
const previousFocus = shallowRef<HTMLElement | null>(null)
let nextDraftId = 0
let unmounted = false

function newDraftId() {
  nextDraftId += 1
  return `new-${nextDraftId}`
}

function resetDrafts() {
  nextDraftId = 0
  showAllErrors.value = false
  drafts.value = props.entries.map((entry) => ({
    ...entry,
    draftId: `saved-${entry.id}`,
    touched: true,
  }))
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      resetDrafts()
      return
    }
    drafts.value = []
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
  const target = previousFocus.value
  previousFocus.value = null
  if (props.open && target?.isConnected) {
    setTimeout(() => {
      if (target.isConnected) target.focus()
    }, 0)
  }
})

function normalizedUrl(value: string): string | null {
  try {
    const parsed = new URL(value.trim())
    if (!['http:', 'https:'].includes(parsed.protocol)) return null
    return parsed.toString()
  } catch {
    return null
  }
}

const errors = computed(() => {
  const next = drafts.value.map(() => ({ name: '', url: '' }))
  const nameCounts = new Map<string, number>()
  const urlCounts = new Map<string, number>()

  for (const row of drafts.value) {
    const name = row.name.trim().toLocaleLowerCase()
    if (name) nameCounts.set(name, (nameCounts.get(name) ?? 0) + 1)
    const url = normalizedUrl(row.url)
    if (url) urlCounts.set(url, (urlCounts.get(url) ?? 0) + 1)
  }

  drafts.value.forEach((row, index) => {
    const name = row.name.trim()
    if (!name) next[index]!.name = '地址名称为必填项。'
    else if ((nameCounts.get(name.toLocaleLowerCase()) ?? 0) > 1) {
      next[index]!.name = '地址名称不能重复。'
    }

    const rawUrl = row.url.trim()
    const url = normalizedUrl(rawUrl)
    if (!rawUrl) next[index]!.url = 'Base URL 为必填项。'
    else if (!url) next[index]!.url = 'Base URL 必须是有效的 HTTP(S) 地址。'
    else if ((urlCounts.get(url) ?? 0) > 1) next[index]!.url = 'Base URL 不能重复。'
  })

  return next
})
const hasErrors = computed(() =>
  drafts.value.length === 0 || errors.value.some((row) => row.name || row.url),
)
const externalAlreadyAdded = computed(() => {
  const external = props.externalUrl ? normalizedUrl(props.externalUrl) : null
  return Boolean(external && drafts.value.some((row) => normalizedUrl(row.url) === external))
})

function shouldShowError(row: DraftRow): boolean {
  return Boolean(showAllErrors.value || row.touched)
}

function updateDraft(index: number, field: 'name' | 'url', value: string) {
  drafts.value = drafts.value.map((row, rowIndex) =>
    rowIndex === index ? { ...row, [field]: value, touched: true } : row,
  )
}

function markTouched(index: number) {
  drafts.value = drafts.value.map((row, rowIndex) =>
    rowIndex === index ? { ...row, touched: true } : row,
  )
}

function addDraft(url = '') {
  drafts.value = [
    ...drafts.value,
    { id: null, name: '', url, draftId: newDraftId(), touched: false },
  ]
}

function canDelete(row: DraftRow) {
  return drafts.value.length > 1 && row.id !== props.selectedBaseUrlId
}

function deleteDisabledReason(row: DraftRow): string | undefined {
  if (props.busy) return '操作进行中'
  if (drafts.value.length <= 1) return '至少需要保留 1 个受管地址'
  if (row.id === props.selectedBaseUrlId) return '当前正在使用该地址，请先切换后再删除'
  return undefined
}

function removeDraft(index: number) {
  const row = drafts.value[index]
  if (!row || !canDelete(row)) return
  drafts.value = drafts.value.filter((_, rowIndex) => rowIndex !== index)
}

function save() {
  showAllErrors.value = true
  if (props.busy || hasErrors.value) return
  emit('save', drafts.value.map(({ id, name, url }) => ({
    id,
    name: name.trim(),
    url: url.trim(),
  })))
}

function handleModelValue(value: boolean) {
  if (!value && props.open && !props.busy) emit('close')
}
</script>

<template>
  <ElDialog
    class="provider-manager-dialog"
    :model-value="open"
    :title="`管理 ${providerName} 的 Base URL`"
    width="min(46rem, calc(100vw - 2rem))"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @update:model-value="handleModelValue"
  >
    <div class="dialog-content">
      <slot name="before-fields" />
      <aside v-if="externalUrl && !externalAlreadyAdded" class="external-callout">
        <p>检测到当前外部地址：<code class="mono">{{ externalUrl }}</code></p>
        <ElButton
          size="small"
          native-type="button"
          aria-label="保存当前外部地址为命名项"
          :disabled="busy"
          @click="addDraft(externalUrl)"
        >
          保存为命名地址
        </ElButton>
      </aside>

      <ol class="draft-list">
        <li v-for="(row, index) in drafts" :key="row.draftId" class="draft-row">
          <label class="field">
            <span>地址名称</span>
            <ElInput
              :model-value="row.name"
              :name="`base-url-name-${index}`"
              placeholder="例如：主用地址"
              :disabled="busy"
              :aria-invalid="shouldShowError(row) && errors[index]?.name ? 'true' : undefined"
              @input="updateDraft(index, 'name', String($event))"
              @blur="markTouched(index)"
            />
            <span v-if="shouldShowError(row) && errors[index]?.name" class="field-error" role="alert">
              {{ errors[index]?.name }}
            </span>
          </label>
          <label class="field url-field">
            <span>Base URL</span>
            <ElInput
              :model-value="row.url"
              :name="`base-url-value-${index}`"
              type="url"
              placeholder="https://api.example.test/v1"
              :disabled="busy"
              :aria-invalid="shouldShowError(row) && errors[index]?.url ? 'true' : undefined"
              @input="updateDraft(index, 'url', String($event))"
              @blur="markTouched(index)"
            />
            <span v-if="shouldShowError(row) && errors[index]?.url" class="field-error" role="alert">
              {{ errors[index]?.url }}
            </span>
          </label>
          <div class="row-actions">
            <span v-if="row.id === selectedBaseUrlId" class="current-badge">当前</span>
            <ElButton
              type="danger"
              plain
              size="small"
              native-type="button"
              :aria-label="`删除地址 ${row.name.trim() || index + 1}`"
              :title="deleteDisabledReason(row)"
              :disabled="busy || !canDelete(row)"
              @click="removeDraft(index)"
            >
              删除
            </ElButton>
          </div>
        </li>
      </ol>

      <ElButton
        class="add-entry-button"
        native-type="button"
        aria-label="新增 Base URL"
        :disabled="busy"
        @click="addDraft()"
      >
        + 新增地址
      </ElButton>
    </div>

    <template #footer>
      <div class="dialog-actions">
        <ElButton native-type="button" :disabled="busy" @click="emit('close')">取消</ElButton>
        <ElButton
          type="primary"
          native-type="button"
          aria-label="保存 Base URL 列表"
          :title="hasErrors ? '请先补全并修正标红项后再保存' : undefined"
          :loading="busy"
          :disabled="hasErrors"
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

.draft-list {
  max-height: min(52vh, 28rem);
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}

.draft-row {
  display: grid;
  grid-template-columns: minmax(9rem, 0.7fr) minmax(14rem, 1.4fr) auto;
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
  font-size: 0.78rem;
  font-weight: 400;
}

.row-actions,
.dialog-actions {
  display: flex;
  align-items: center;
  gap: 0.45rem;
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

.external-callout {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  border: 1px solid var(--warning-border);
  border-radius: var(--radius-md);
  padding: 0.65rem 0.75rem;
  background: var(--warning-soft);
  color: var(--warning);
  font-size: 0.84rem;
}

.external-callout p {
  margin: 0;
  overflow-wrap: anywhere;
}

@media (max-width: 720px) {
  .draft-row {
    grid-template-columns: 1fr;
  }

  .row-actions {
    justify-content: space-between;
  }

  .external-callout {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
