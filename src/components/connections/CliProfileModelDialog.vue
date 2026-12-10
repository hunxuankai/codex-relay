<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElCheckbox, ElDialog, ElInput, ElTag } from 'element-plus'
import type { ProfileModelSource } from '../../types/cliProfile'
import { MODEL_ID_PATTERN } from '../../utils/cliProfileNaming'

export interface CliModelCandidate {
  id: string
  manual: boolean
  fetched: boolean
}

const props = withDefaults(defineProps<{
  open: boolean
  profileName: string
  candidateScope: string
  command: string | null
  currentModel: string | null
  modelSource: ProfileModelSource
  candidates: readonly CliModelCandidate[]
  linked: boolean
  networkProxyEnabled: boolean
  busy: boolean
  errorMessage?: string | null
}>(), { errorMessage: null })

const emit = defineEmits<{
  cancel: []
  add: [modelId: string]
  remove: [modelId: string]
  fetch: [useProxy: boolean]
  copy: [command: string]
}>()

const selectedModel = shallowRef('')
const modelDraft = shallowRef('')
const attempted = shallowRef(false)
const useProxy = shallowRef(false)
const previousFocus = shallowRef<HTMLElement | null>(null)
let unmounted = false

const modelError = computed(() => {
  const modelId = modelDraft.value.trim()
  if (!attempted.value) return null
  if (!modelId) return '请输入模型 ID。'
  if (!MODEL_ID_PATTERN.test(modelId)) return '模型 ID 格式无效，仅支持 ASCII 字母、数字、-、_、.、/ 和 :。'
  if (modelId === props.currentModel) return '该模型已是当前默认模型，无需重复添加。'
  if (props.candidates.some((candidate) => candidate.id === modelId && candidate.manual)) return '该模型已是手动候选。'
  return null
})
const commandPreview = computed(() => {
  const candidate = props.candidates.find((item) => item.id === selectedModel.value)
  return props.command && candidate ? `${props.command} -m ${candidate.id}` : null
})

function resetDraft() {
  selectedModel.value = ''
  modelDraft.value = ''
  attempted.value = false
  useProxy.value = false
}

watch(() => props.open, async (open) => {
  if (open) {
    previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
    resetDraft()
    await nextTick()
    return
  }
  resetDraft()
  await nextTick()
  if (!unmounted && previousFocus.value?.isConnected) previousFocus.value.focus()
  previousFocus.value = null
})

watch(() => [props.profileName, props.candidateScope], resetDraft)

onBeforeUnmount(() => {
  unmounted = true
  previousFocus.value = null
  resetDraft()
})

function handleModelValue(value: boolean) {
  if (!value && props.open && !props.busy) emit('cancel')
}

function addModel() {
  attempted.value = true
  const modelId = modelDraft.value.trim()
  if (props.busy || modelError.value) return
  emit('add', modelId)
  modelDraft.value = ''
  attempted.value = false
}
</script>

<template>
  <ElDialog
    class="cli-profile-model-dialog"
    :model-value="open"
    :title="`模型候选 · ${profileName}`"
    width="min(40rem, calc(100vw - 2rem))"
    top="min(7vh, 2.5rem)"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @update:model-value="handleModelValue"
  >
    <section v-if="open" class="model-dialog-content" :aria-busy="busy">
      <p class="model-dialog-help">
        当前默认模型：<strong>{{ modelSource === 'unavailable' ? '无法安全显示' : currentModel ?? '未设置' }}</strong>
        <ElTag v-if="modelSource === 'default'" type="info" effect="plain" size="small">继承默认配置</ElTag>
        选择候选后复制的命令只对本次启动使用模型覆盖，不会修改 Profile。
      </p>

      <div v-if="errorMessage" class="model-dialog-error" role="alert">{{ errorMessage }}</div>

      <form class="model-add-form" aria-label="手动添加模型候选" @submit.prevent="addModel">
        <label class="model-field">
          <span>模型 ID</span>
          <ElInput
            v-model="modelDraft"
            name="cli-model-id"
            placeholder="例如：gpt-6.2-sol"
            autocomplete="off"
            :disabled="busy"
            aria-label="手动模型 ID"
            @keydown.enter.prevent="addModel"
          />
          <span v-if="modelError" class="field-error" role="alert">{{ modelError }}</span>
        </label>
        <ElButton native-type="button" type="primary" :disabled="busy || Boolean(modelError)" @click="addModel">
          添加模型
        </ElButton>
      </form>

      <section class="model-candidate-section" aria-label="可用模型候选">
        <h3>模型候选</h3>
        <p v-if="!candidates.length" class="model-empty">尚无候选模型。你可以手动添加{{ linked ? '或尝试获取' : '' }}。</p>
        <ul v-else class="model-candidate-list">
          <li v-for="candidate in candidates" :key="candidate.id">
            <button
              class="model-candidate-select"
              type="button"
              :aria-label="`选择模型 ${candidate.id}`"
              :aria-pressed="selectedModel === candidate.id"
              :disabled="busy"
              @click="selectedModel = candidate.id"
            >
              <code>{{ candidate.id }}</code>
              <span class="model-source-tags">
                <ElTag v-if="candidate.manual" type="info" effect="plain" size="small">手动</ElTag>
                <ElTag v-if="candidate.fetched" type="success" effect="plain" size="small">获取</ElTag>
              </span>
            </button>
            <ElButton
              v-if="candidate.manual"
              class="remove-model-button"
              type="danger"
              plain
              native-type="button"
              :aria-label="`移除手动模型 ${candidate.id}`"
              :disabled="busy"
              @click="emit('remove', candidate.id)"
            >
              移除
            </ElButton>
          </li>
        </ul>
      </section>

      <div v-if="linked" class="model-fetch-row">
        <ElCheckbox v-if="networkProxyEnabled" v-model="useProxy" :disabled="busy">
          使用 Relay 网络代理
        </ElCheckbox>
        <p v-else class="model-fetch-hint">模型获取默认直连；Relay 网络代理当前未启用。</p>
        <ElButton
          native-type="button"
          :loading="busy"
          :disabled="busy"
          aria-label="获取模型列表"
          @click="emit('fetch', useProxy && networkProxyEnabled)"
        >
          获取模型列表
        </ElButton>
      </div>

      <div class="model-command-preview" aria-live="polite">
        <code v-if="commandPreview">{{ commandPreview }}</code>
        <span v-else>选择一个模型后即可复制带模型覆盖的启动命令。</span>
        <ElButton
          native-type="button"
          type="primary"
          plain
          :disabled="busy || !commandPreview"
          aria-label="复制带模型的启动命令"
          @click="commandPreview && emit('copy', commandPreview)"
        >
          复制命令
        </ElButton>
      </div>
    </section>
    <template #footer>
      <div class="model-dialog-footer">
        <ElButton native-type="button" :disabled="busy" @click="emit('cancel')">关闭</ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
.model-dialog-content,
.model-candidate-section {
  display: grid;
  gap: 0.75rem;
  min-width: 0;
}

.model-dialog-help,
.model-empty,
.model-fetch-hint {
  margin: 0;
  color: var(--text-secondary);
  font-size: 0.84rem;
  line-height: 1.55;
}

.model-dialog-help :deep(.el-tag) {
  margin: 0 0.3rem;
}

.model-add-form {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: 0.65rem;
}

.model-field {
  display: grid;
  gap: 0.3rem;
  color: var(--text-secondary);
  font-size: 0.82rem;
}

.field-error,
.model-dialog-error {
  color: var(--danger);
  font-size: 0.8rem;
}

.model-candidate-section h3 {
  margin: 0;
  font-size: 0.9rem;
}

.model-candidate-list {
  display: grid;
  gap: 0.45rem;
  max-height: 13rem;
  overflow-y: auto;
  margin: 0;
  padding: 0;
  list-style: none;
}

.model-candidate-list li,
.model-candidate-select,
.model-source-tags,
.model-fetch-row,
.model-command-preview,
.model-dialog-footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
  min-width: 0;
}

.model-candidate-list li,
.model-command-preview,
.model-fetch-row {
  justify-content: space-between;
}

.model-candidate-select {
  flex: 1 1 16rem;
  justify-content: space-between;
  min-height: 36px;
  padding: 0.4rem 0.6rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
  color: var(--text-primary);
  cursor: pointer;
  text-align: left;
}

.model-candidate-select[aria-pressed='true'] {
  border-color: var(--accent);
  background: var(--surface-muted);
}

.model-candidate-select:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.model-candidate-select code,
.model-command-preview code {
  overflow-wrap: anywhere;
}

.remove-model-button {
  min-height: 32px;
}

.model-fetch-row {
  padding-top: 0.2rem;
}

.model-command-preview {
  padding: 0.6rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface-muted);
}

.model-dialog-footer {
  justify-content: flex-end;
}

@media (max-width: 640px) {
  .model-add-form {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
