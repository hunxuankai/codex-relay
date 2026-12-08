<script setup lang="ts">
import { computed, nextTick, reactive, useId, useTemplateRef, watch } from 'vue'
import { ElButton, ElCheckbox, ElInput, ElOption, ElSelect, ElSwitch, ElTag } from 'element-plus'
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
    mode: EditorMode
    provider: ProviderProfile | null
    fingerprints: FileSetFingerprint
    busy: boolean
    existingIds?: readonly string[]
    modelCatalog?: readonly ModelCatalogItem[]
  }>(),
  { existingIds: () => [], modelCatalog: () => [] },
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

watch(
  () => [props.mode, props.provider] as const,
  () => {
    draft.id = props.provider?.id ?? ''
    draft.name = props.provider?.name ?? ''
    draft.baseUrlName = ''
    draft.baseUrl = ''
    draft.models = [...(props.provider?.models ?? [])]
    draft.apiKeyName = ''
    draft.apiKey = ''
    draft.fastEnabled = props.provider?.fastEnabled ?? false
    draft.activateAfterSave = false
    draft.syncIfActive = false
    clearErrors()
  },
  { immediate: true },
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

function clearErrors() {
  errors.id = ''
  errors.name = ''
  errors.baseUrlName = ''
  errors.baseUrl = ''
  errors.models = ''
  errors.apiKeyName = ''
  errors.apiKey = ''
}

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
</script>

<template>
  <section class="provider-editor" :aria-label="mode === 'create' ? '新增 Provider' : '编辑 Provider'">
    <header class="editor-header">
      <div class="editor-heading">
        <div class="editor-title-row">
          <h2 class="editor-title">{{ mode === 'create' ? '新增 Provider' : `编辑 ${provider?.name}` }}</h2>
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
      <ElButton native-type="button" :disabled="busy" @click="emit('cancel')">取消</ElButton>
    </header>

    <p v-if="mode === 'edit' && provider?.isActive" class="current-notice" role="note">
      这是当前 Provider。修改名称、模型或 Fast 后，可在底部勾选立即同步当前 Codex 配置。
    </p>

    <form ref="form" class="editor-form" novalidate @submit.prevent="submit">
      <div class="form-row-2">
        <label class="field">
          <span>Provider ID</span>
          <ElInput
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

      <div class="editor-footer">
        <ElButton
          class="submit-button"
          type="primary"
          native-type="submit"
          :loading="busy"
          :disabled="busy"
        >
          {{ busy ? '正在保存…' : '保存 Provider' }}
        </ElButton>
        <ElButton native-type="button" :disabled="busy" @click="emit('cancel')">取消</ElButton>
      </div>
    </form>
  </section>
</template>

<style scoped>
.provider-editor {
  display: grid;
  gap: 0.85rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 1rem;
  background: var(--surface);
}

.editor-form,
.field {
  display: grid;
  gap: 0.75rem;
}

.editor-header {
  display: flex;
  align-items: start;
  justify-content: space-between;
  gap: 0.75rem;
  padding-bottom: 0.65rem;
  border-bottom: 1px solid var(--border-subtle);
}

.editor-heading {
  display: grid;
  gap: 0.25rem;
}

.editor-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
}

.editor-title,
.editor-subtitle {
  margin: 0;
}

.editor-title {
  font-size: 1.1rem;
  font-weight: 700;
}

.editor-subtitle {
  font-size: 0.82rem;
  color: var(--text-secondary);
}

.form-row-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.75rem;
}

.field {
  gap: 0.3rem;
  font-size: 0.85rem;
  font-weight: 600;
  color: var(--text-primary);
}

.field :deep(.el-input__inner) {
  font: inherit;
  font-weight: 400;
}

.field :deep(.el-select) {
  width: 100%;
}

.fast-box {
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 0.65rem 0.75rem;
  background: var(--surface-muted);
}

.fast-control {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.85rem;
}

.fast-copy {
  display: grid;
  gap: 0.15rem;
}

.fast-title {
  font-size: 0.86rem;
  font-weight: 650;
}

.field-error {
  color: var(--danger);
  font-size: 0.8rem;
  font-weight: 400;
}

.field-hint {
  color: var(--text-secondary);
  font-size: 0.8rem;
  font-weight: 400;
}

.current-notice {
  margin: 0;
  border: 1px solid var(--warning-border);
  border-radius: var(--radius-md);
  padding: 0.55rem 0.75rem;
  background: var(--warning-soft);
  color: var(--warning);
  font-size: 0.83rem;
}

.checkbox-row {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem 1rem;
}

.check-field {
  display: flex;
  align-items: center;
  gap: 0.45rem;
}

.editor-footer {
  display: flex;
  align-items: center;
  gap: 0.55rem;
  padding-top: 0.35rem;
}

.submit-button {
  font-weight: 600;
}

@media (max-width: 620px) {
  .form-row-2 {
    grid-template-columns: 1fr;
  }
}
</style>
