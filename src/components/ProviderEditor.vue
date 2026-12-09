<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onScopeDispose, reactive, shallowRef, useId, useTemplateRef, watch } from 'vue'
import { ElButton, ElCheckbox, ElDialog, ElInput, ElOption, ElSelect, ElSwitch, ElTag } from 'element-plus'
import type { InputInstance } from 'element-plus'
import type {
  CreateProviderInput,
  FileSetFingerprint,
  ModelCatalogItem,
  ProviderProfile,
  UpdateProviderInput,
} from '../types/provider'
import ApiKeyInput from './ApiKeyInput.vue'

type EditorMode = 'create' | 'edit'

const props = withDefaults(
  defineProps<{
    open?: boolean
    mode: EditorMode
    provider: ProviderProfile | null
    fingerprints: FileSetFingerprint | null
    busy: boolean
    errorMessage?: string | null
    existingIds?: readonly string[]
    modelCatalog?: readonly ModelCatalogItem[]
  }>(),
  { open: true, errorMessage: null, existingIds: () => [], modelCatalog: () => [] },
)

const emit = defineEmits<{
  submit: [input: CreateProviderInput | UpdateProviderInput]
  cancel: []
}>()

const uid = useId()
const modelsSelectId = `${uid}-models`
const modelHintId = `${uid}-model-hint`
const fastDescId = 'provider-editor-fast-description'

const draft = reactive({
  id: '',
  name: '',
  baseUrlName: '',
  baseUrl: '',
  models: [] as string[],
  apiKeyName: '',
  apiKey: '',
  fastEnabled: false,
  activateAfterSave: false,
  syncIfActive: false,
})
const errors = reactive({
  id: '',
  name: '',
  baseUrlName: '',
  baseUrl: '',
  models: '',
  apiKeyName: '',
  apiKey: '',
})
const form = useTemplateRef<HTMLFormElement>('form')
const idInput = useTemplateRef<InputInstance>('idInput')
const nameInput = useTemplateRef<InputInstance>('nameInput')
const previousFocus = shallowRef<HTMLElement | null>(null)
let focusTimer: ReturnType<typeof setTimeout> | null = null
let unmounted = false

const preferenceModel = computed(() => {
  const savedModel = props.mode === 'edit' ? props.provider?.selectedModel : null
  if (savedModel && draft.models.includes(savedModel)) return savedModel
  return draft.models[0] ?? null
})
const fastSupported = computed(() =>
  props.modelCatalog.some(
    (model) => model.id === preferenceModel.value && model.supportsFast,
  ),
)
const fastDescription = computed(() => {
  if (!preferenceModel.value) return '选择支持 Fast 的偏好模型后可开启。'
  return fastSupported.value
    ? 'Fast 使用 priority 服务层，可能产生额外费用。'
    : `${preferenceModel.value} 不支持 Fast，Fast 保持关闭。`
})
const activeFieldsChanged = computed(() => {
  if (props.mode !== 'edit' || !props.provider?.isActive) return false
  return (
    draft.name.trim() !== props.provider.name ||
    JSON.stringify(draft.models) !== JSON.stringify(props.provider.models) ||
    draft.fastEnabled !== props.provider.fastEnabled
  )
})
const isDirty = computed(() => {
  if (props.mode === 'create') {
    return Boolean(
      draft.id.trim() ||
      draft.name.trim() ||
      draft.baseUrlName.trim() ||
      draft.baseUrl.trim() ||
      draft.models.length > 0 ||
      draft.apiKeyName.trim() ||
      draft.apiKey.trim(),
    )
  }
  if (!props.provider) return false
  return (
    draft.name.trim() !== props.provider.name ||
    JSON.stringify(draft.models) !== JSON.stringify(props.provider.models) ||
    draft.fastEnabled !== props.provider.fastEnabled
  )
})
const canSyncActiveChanges = computed(() => activeFieldsChanged.value)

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
    if (unmounted || !props.open) return
    if (props.mode === 'create') idInput.value?.focus()
    else nameInput.value?.focus()
  }, 0)
}

function clearErrors() {
  errors.id = ''
  errors.name = ''
  errors.baseUrlName = ''
  errors.baseUrl = ''
  errors.models = ''
  errors.apiKeyName = ''
  errors.apiKey = ''
}

function resetDraft() {
  draft.id = props.mode === 'edit' ? (props.provider?.id ?? '') : ''
  draft.name = props.mode === 'edit' ? (props.provider?.name ?? '') : ''
  draft.baseUrlName = ''
  draft.baseUrl = ''
  draft.models = props.mode === 'edit' ? [...(props.provider?.models ?? [])] : []
  draft.apiKeyName = ''
  draft.apiKey = ''
  draft.fastEnabled = props.mode === 'edit' ? (props.provider?.fastEnabled ?? false) : false
  draft.activateAfterSave = false
  draft.syncIfActive = false
  clearErrors()
}

watch(
  () => props.open,
  async (open, wasOpen) => {
    if (open) {
      if (!wasOpen) {
        previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      }
      resetDraft()
      await nextTick()
      if (!unmounted) scheduleFocus()
      return
    }
    clearFocusTimer()
    draft.apiKey = ''
    resetDraft()
    await nextTick()
    if (!unmounted && previousFocus.value?.isConnected) {
      previousFocus.value.focus()
    }
    previousFocus.value = null
  },
  { immediate: true },
)

watch(
  [() => props.mode, () => props.provider?.id ?? null],
  () => {
    if (props.open) resetDraft()
  },
)

watch(
  fastSupported,
  (supported) => {
    if (!supported) draft.fastEnabled = false
  },
  { immediate: true },
)

watch(canSyncActiveChanges, (canSync) => {
  if (!canSync) draft.syncIfActive = false
})

function normalizeId() {
  draft.id = draft.id.trim().toLowerCase()
}

function validate() {
  clearErrors()
  normalizeId()
  if (!draft.id) errors.id = 'Provider ID 为必填项。'
  else if (!/^[a-z0-9_-]+$/.test(draft.id)) errors.id = 'Provider ID 仅支持小写字母、数字、_ 和 -。'
  else if (props.mode === 'create' && props.existingIds.includes(draft.id)) {
    errors.id = 'Provider ID 已存在。'
  }
  if (!draft.name.trim()) errors.name = '名称为必填项。'
  if (props.mode === 'create') {
    if (!draft.baseUrlName.trim()) errors.baseUrlName = '地址名称为必填项。'
    if (!draft.baseUrl.trim()) {
      errors.baseUrl = 'Base URL 为必填项。'
    } else {
      try {
        const url = new URL(draft.baseUrl.trim())
        if (!['http:', 'https:'].includes(url.protocol)) {
          errors.baseUrl = 'Base URL 必须使用 HTTP 或 HTTPS。'
        }
      } catch {
        errors.baseUrl = 'Base URL 必须是有效的网址。'
      }
    }
    if (!draft.apiKeyName.trim()) errors.apiKeyName = '密钥名称为必填项。'
    if (!draft.apiKey.trim()) errors.apiKey = 'API Key 为必填项。'
  }
  if (draft.models.length === 0) errors.models = '请至少选择一个可用模型。'
  return Object.values(errors).every((message) => !message)
}

async function submit() {
  if (props.busy || !props.fingerprints) return
  if (!validate()) {
    await nextTick()
    form.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
    return
  }
  const common = {
    id: draft.id,
    name: draft.name.trim(),
    wireApi: 'responses',
    models: [...draft.models],
    expectedFiles: props.fingerprints,
  }
  if (props.mode === 'create') {
    emit('submit', {
      ...common,
      baseUrlName: draft.baseUrlName.trim(),
      baseUrl: draft.baseUrl.trim(),
      apiKeyName: draft.apiKeyName.trim(),
      apiKey: draft.apiKey.trim(),
      fastEnabled: draft.fastEnabled,
      activateAfterSave: draft.activateAfterSave,
    })
    return
  }
  emit('submit', {
    ...common,
    fastEnabled: draft.fastEnabled,
    syncIfActive: canSyncActiveChanges.value ? draft.syncIfActive : false,
  })
}

function cancel() {
  if (props.busy) return
  draft.apiKey = ''
  emit('cancel')
}

function handleModelValue(value: boolean) {
  if (!value && props.open && !props.busy) cancel()
}

onBeforeUnmount(() => {
  unmounted = true
  clearFocusTimer()
  draft.apiKey = ''
  previousFocus.value = null
})

onScopeDispose(() => {
  draft.apiKey = ''
})
</script>

<template>
  <ElDialog
    class="provider-editor-dialog"
    :model-value="open"
    :title="mode === 'create' ? '新增 Provider' : `编辑 ${provider?.name ?? 'Provider'}`"
    width="min(42rem, calc(100vw - 2rem))"
    top="min(6vh, 2.5rem)"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @update:model-value="handleModelValue"
    @opened="scheduleFocus"
  >
    <template #header>
      <div class="editor-heading">
        <div class="editor-title-row">
          <h2 class="editor-title">{{ mode === 'create' ? '新增 Provider' : `编辑 ${provider?.name ?? 'Provider'}` }}</h2>
          <ElTag v-if="isDirty" type="warning" effect="plain" size="small" round>未保存更改</ElTag>
        </div>
        <p class="editor-subtitle">
          {{
            mode === 'create'
              ? '创建后将写入 config.toml，并在首次保存前自动创建事务备份。'
              : `ID：${provider?.id ?? ''}（不可修改）· 地址与 API Key 可在详情页独立管理。`
          }}
        </p>
      </div>
    </template>

    <form
      v-if="open"
      ref="form"
      class="editor-form"
      :aria-label="mode === 'create' ? '新增 Provider' : '编辑 Provider'"
      novalidate
      @submit.prevent="submit"
    >
      <p v-if="errorMessage" class="editor-error" role="alert">{{ errorMessage }}</p>

      <p v-if="mode === 'edit' && provider?.isActive" class="current-notice" role="note">
        这是当前 Provider。修改名称、模型或 Fast 后，可在底部勾选立即同步当前 Codex 配置。
      </p>

      <div class="form-row-2">
        <label class="field">
          <span>Provider ID</span>
          <ElInput
            ref="idInput"
            v-model="draft.id"
            name="provider-id"
            placeholder="例如：openai-main"
            :disabled="busy || mode === 'edit'"
            :aria-invalid="errors.id ? 'true' : undefined"
            :aria-describedby="errors.id ? `${uid}-id-error` : undefined"
            autocomplete="off"
            @input="normalizeId"
          />
          <span v-if="errors.id" :id="`${uid}-id-error`" class="field-error" role="alert">{{ errors.id }}</span>
        </label>

        <label class="field">
          <span>显示名称</span>
          <ElInput
            ref="nameInput"
            v-model="draft.name"
            name="provider-name"
            placeholder="例如：主力 OpenAI 中转"
            :disabled="busy"
            :aria-invalid="errors.name ? 'true' : undefined"
            :aria-describedby="errors.name ? `${uid}-name-error` : undefined"
            autocomplete="off"
          />
          <span v-if="errors.name" :id="`${uid}-name-error`" class="field-error" role="alert">{{ errors.name }}</span>
        </label>
      </div>

      <div v-if="mode === 'create'" class="form-row-2">
        <label class="field">
          <span>初始地址名称</span>
          <ElInput
            v-model="draft.baseUrlName"
            name="base-url-name"
            placeholder="例如：主用地址"
            :disabled="busy"
            :aria-invalid="errors.baseUrlName ? 'true' : undefined"
            :aria-describedby="errors.baseUrlName ? `${uid}-url-name-error` : undefined"
            autocomplete="off"
          />
          <span v-if="errors.baseUrlName" :id="`${uid}-url-name-error`" class="field-error" role="alert">
            {{ errors.baseUrlName }}
          </span>
        </label>

        <label class="field">
          <span>Base URL</span>
          <ElInput
            v-model="draft.baseUrl"
            name="base-url"
            type="url"
            placeholder="https://api.example.test/v1"
            :disabled="busy"
            :aria-invalid="errors.baseUrl ? 'true' : undefined"
            :aria-describedby="errors.baseUrl ? `${uid}-url-error` : undefined"
            autocomplete="off"
          />
          <span v-if="errors.baseUrl" :id="`${uid}-url-error`" class="field-error" role="alert">{{ errors.baseUrl }}</span>
        </label>
      </div>

      <div class="form-row-2">
        <label class="field">
          <span>Wire API</span>
          <ElInput name="wire-api" model-value="responses" disabled />
        </label>

        <label v-if="mode === 'create'" class="field">
          <span>初始密钥名称</span>
          <ElInput
            v-model="draft.apiKeyName"
            name="api-key-name"
            placeholder="例如：主用密钥"
            :disabled="busy"
            :aria-invalid="errors.apiKeyName ? 'true' : undefined"
            :aria-describedby="errors.apiKeyName ? `${uid}-key-name-error` : undefined"
            autocomplete="off"
          />
          <span v-if="errors.apiKeyName" :id="`${uid}-key-name-error`" class="field-error" role="alert">
            {{ errors.apiKeyName }}
          </span>
        </label>
      </div>

      <div v-if="mode === 'create'" class="field">
        <ApiKeyInput
          v-model="draft.apiKey"
          :disabled="busy"
          :invalid="Boolean(errors.apiKey)"
          :described-by="errors.apiKey ? `${uid}-key-error` : undefined"
        />
        <span v-if="errors.apiKey" :id="`${uid}-key-error`" class="field-error" role="alert">{{ errors.apiKey }}</span>
      </div>

      <div class="field">
        <label :for="modelsSelectId">可用模型</label>
        <ElSelect
          :id="modelsSelectId"
          v-model="draft.models"
          name="models"
          multiple
          :disabled="busy"
          placeholder="请选择一个或多个模型"
          :aria-invalid="errors.models ? 'true' : undefined"
          :aria-describedby="errors.models ? `${uid}-models-error ${modelHintId}` : modelHintId"
        >
          <ElOption
            v-for="model in modelCatalog ?? []"
            :key="model.id"
            :label="model.id"
            :value="model.id"
          />
        </ElSelect>
        <span :id="modelHintId" class="field-hint">
          第一个选择的模型会成为初始偏好；推理强度可在详情页按模型单独设置。
          <template v-if="provider?.selectedModel"> 当前偏好：{{ provider.selectedModel }}</template>
        </span>
        <span v-if="errors.models" :id="`${uid}-models-error`" class="field-error" role="alert">
          {{ errors.models }}
        </span>
      </div>

      <div class="fast-box">
        <div class="fast-control">
          <div class="fast-copy">
            <span class="fast-title">Fast 服务层</span>
            <span :id="fastDescId" class="field-hint">{{ fastDescription }}</span>
          </div>
          <ElSwitch
            v-model="draft.fastEnabled"
            :disabled="busy || !fastSupported"
            aria-label="Fast"
            :aria-describedby="fastDescId"
          />
        </div>
      </div>

      <div v-if="mode === 'create' || canSyncActiveChanges" class="checkbox-row">
        <ElCheckbox
          v-if="mode === 'create'"
          v-model="draft.activateAfterSave"
          class="check-field"
          name="activate-after-save"
          :disabled="busy"
        >
          保存后立即启用为当前全局 Provider
        </ElCheckbox>
        <ElCheckbox
          v-if="canSyncActiveChanges"
          v-model="draft.syncIfActive"
          class="check-field"
          name="sync-if-active"
          :disabled="busy"
        >
          保存后立即同步当前 Codex 配置
        </ElCheckbox>
      </div>
    </form>

    <template #footer>
      <div class="editor-footer">
        <ElButton native-type="button" :disabled="busy" @click="cancel">取消</ElButton>
        <ElButton
          class="submit-button"
          type="primary"
          native-type="button"
          :loading="busy"
          :disabled="busy"
          @click="submit"
        >
          {{ busy ? '正在保存…' : '保存 Provider' }}
        </ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
.editor-heading {
  display: grid;
  gap: 0.2rem;
  min-width: 0;
}

.editor-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.editor-title,
.editor-subtitle,
.current-notice,
.editor-error {
  margin: 0;
}

.editor-title {
  font-size: 1.05rem;
  font-weight: 650;
  color: var(--text-primary);
}

.editor-subtitle {
  font-size: 0.8rem;
  color: var(--text-secondary);
}

.editor-form,
.field {
  display: grid;
  gap: 0.7rem;
}

.field {
  gap: 0.25rem;
  min-width: 0;
  font-size: 0.84rem;
  font-weight: 600;
  color: var(--text-primary);
}

.form-row-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.65rem 0.75rem;
}

.editor-error {
  border: 1px solid var(--danger-border);
  border-radius: var(--radius-md);
  padding: 0.55rem 0.75rem;
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 0.82rem;
}

.current-notice {
  border: 1px solid var(--accent-border);
  border-radius: var(--radius-md);
  padding: 0.55rem 0.75rem;
  background: var(--accent-soft);
  color: var(--text-primary);
  font-size: 0.82rem;
}

.field-hint {
  color: var(--text-secondary);
  font-size: 0.78rem;
  font-weight: 400;
}

.field-error {
  color: var(--danger);
  font-size: 0.78rem;
  font-weight: 400;
}

.fast-box {
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 0.65rem 0.8rem;
  background: var(--surface-muted);
}

.fast-control {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
}

.fast-copy {
  display: grid;
  gap: 0.15rem;
}

.fast-title {
  font-size: 0.86rem;
  font-weight: 600;
  color: var(--text-primary);
}

.checkbox-row {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem 1rem;
}

.editor-footer {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.5rem;
}

@media (max-width: 620px) {
  .form-row-2 {
    grid-template-columns: 1fr;
  }
}
</style>
