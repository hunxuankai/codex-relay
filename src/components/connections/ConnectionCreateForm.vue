<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onScopeDispose, reactive, shallowRef, useTemplateRef, watch } from 'vue'
import { ElButton, ElDialog, ElInput } from 'element-plus'
import type { InputInstance } from 'element-plus'
import type { CreateConnectionInput } from '../../types/connection'

const props = withDefaults(
  defineProps<{
    open?: boolean
    busy: boolean
    errorMessage?: string | null
    refreshing?: boolean
  }>(),
  { open: true, errorMessage: null, refreshing: false },
)
const emit = defineEmits<{
  create: [draft: Omit<CreateConnectionInput, 'expectedFiles'>]
  cancel: []
  refresh: []
}>()

const nameInput = useTemplateRef<InputInstance>('nameInput')
const previousFocus = shallowRef<HTMLElement | null>(null)
let focusTimer: ReturnType<typeof setTimeout> | null = null
let unmounted = false

const draft = reactive({
  name: '',
  baseUrlName: '主地址',
  baseUrl: '',
  apiKeyName: '主密钥',
  apiKey: '',
})
const attempted = shallowRef(false)

function clearFocusTimer() {
  if (focusTimer !== null) {
    clearTimeout(focusTimer)
    focusTimer = null
  }
}

function scheduleFocus() {
  clearFocusTimer()
  focusTimer = setTimeout(() => {
    focusTimer = null
    if (!unmounted && props.open) nameInput.value?.focus()
  }, 0)
}

function resetDraft() {
  draft.name = ''
  draft.baseUrlName = '主地址'
  draft.baseUrl = ''
  draft.apiKeyName = '主密钥'
  draft.apiKey = ''
  attempted.value = false
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      resetDraft()
      await nextTick()
      if (!unmounted) scheduleFocus()
      return
    }
    clearFocusTimer()
    resetDraft()
    await nextTick()
    if (!unmounted && previousFocus.value?.isConnected) {
      previousFocus.value.focus()
    }
    previousFocus.value = null
  },
  { immediate: true },
)

const urlError = computed(() => {
  const raw = draft.baseUrl.trim()
  if (!raw) return 'Base URL 为必填项。'
  try {
    const parsed = new URL(raw)
    if (!['http:', 'https:'].includes(parsed.protocol)) return 'Base URL 必须使用 HTTP 或 HTTPS。'
    return ''
  } catch {
    return '请输入有效的 HTTP(S) 地址，例如 https://api.example.test/v1。'
  }
})

const canSubmit = computed(() =>
  Boolean(
    draft.name.trim() &&
    draft.baseUrlName.trim() &&
    !urlError.value &&
    draft.apiKeyName.trim() &&
    draft.apiKey.trim(),
  ),
)

function submit() {
  if (props.busy) return
  attempted.value = true
  if (!canSubmit.value) return
  const input = {
    name: draft.name.trim(),
    baseUrlName: draft.baseUrlName.trim(),
    baseUrl: draft.baseUrl.trim(),
    apiKeyName: draft.apiKeyName.trim(),
    apiKey: draft.apiKey.trim(),
  }
  emit('create', input)
}

function cancel() {
  if (props.busy) return
  resetDraft()
  emit('cancel')
}

function handleModelValue(value: boolean) {
  if (!value && props.open && !props.busy) cancel()
}

onBeforeUnmount(() => {
  unmounted = true
  clearFocusTimer()
  resetDraft()
  previousFocus.value = null
})

onScopeDispose(() => {
  draft.apiKey = ''
})
</script>

<template>
  <ElDialog
    class="connection-create-dialog"
    :model-value="open"
    title="新建连接档案"
    width="min(36rem, calc(100vw - 2rem))"
    top="min(8vh, 3rem)"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @update:model-value="handleModelValue"
    @opened="scheduleFocus"
  >
    <form v-if="open" class="connection-form" aria-label="新建连接档案" novalidate @submit.prevent="submit">
      <p class="form-subtitle">录入首个地址和密钥，创建后可随时追加更多命名条目。</p>

      <div v-if="errorMessage" class="dialog-error" role="alert">
        <span>{{ errorMessage }}</span>
        <ElButton
          size="small"
          native-type="button"
          aria-label="刷新档案基线"
          :loading="refreshing"
          :disabled="busy || refreshing"
          @click="emit('refresh')"
        >
          刷新基线
        </ElButton>
      </div>

      <div class="form-grid">
        <label class="field field--full">
          <span>档案名称</span>
          <ElInput
            ref="nameInput"
            v-model="draft.name"
            name="connection-name"
            placeholder="例如：主力多节点集群"
            :disabled="busy"
            maxlength="100"
          />
          <span v-if="attempted && !draft.name.trim()" class="field-error" role="alert">档案名称为必填项。</span>
        </label>

        <label class="field">
          <span>首个地址名称</span>
          <ElInput v-model="draft.baseUrlName" placeholder="例如：主地址" :disabled="busy" />
          <span v-if="attempted && !draft.baseUrlName.trim()" class="field-error" role="alert">地址名称为必填项。</span>
        </label>

        <label class="field">
          <span>Base URL</span>
          <ElInput
            v-model="draft.baseUrl"
            name="connection-url"
            type="url"
            placeholder="https://example.test/v1"
            :disabled="busy"
          />
          <span v-if="attempted && urlError" class="field-error" role="alert">{{ urlError }}</span>
        </label>

        <label class="field">
          <span>首个 Key 名称</span>
          <ElInput v-model="draft.apiKeyName" placeholder="例如：主密钥" :disabled="busy" />
          <span v-if="attempted && !draft.apiKeyName.trim()" class="field-error" role="alert">Key 名称为必填项。</span>
        </label>

        <label class="field">
          <span>API Key</span>
          <ElInput
            v-model="draft.apiKey"
            name="connection-key"
            type="password"
            show-password
            placeholder="输入 API Key"
            autocomplete="off"
            :disabled="busy"
          />
          <span v-if="attempted && !draft.apiKey.trim()" class="field-error" role="alert">API Key 为必填项。</span>
        </label>
      </div>
    </form>

    <template #footer>
      <div class="connection-actions">
        <ElButton native-type="button" :disabled="busy" @click="cancel">取消</ElButton>
        <ElButton
          native-type="button"
          type="primary"
          :loading="busy"
          :disabled="busy || !canSubmit"
          :title="!canSubmit ? '请先填齐档案名称、有效 HTTP(S) 地址与 API Key' : undefined"
          @click="submit"
        >
          创建档案
        </ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
.connection-form {
  display: grid;
  gap: 0.75rem;
}

.form-subtitle {
  margin: 0;
  font-size: 0.82rem;
  color: var(--text-secondary);
}

.dialog-error {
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

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.65rem 0.75rem;
}

.field {
  display: grid;
  gap: 0.25rem;
  min-width: 0;
  font-size: 0.83rem;
  font-weight: 600;
}

.field--full {
  grid-column: 1 / -1;
}

.field-error {
  color: var(--danger);
  font-size: 0.78rem;
  font-weight: 400;
}

.connection-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.5rem;
}

@media (max-width: 620px) {
  .form-grid {
    grid-template-columns: 1fr;
  }
}
</style>
