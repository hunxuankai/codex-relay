<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElCheckbox, ElDialog, ElInput, ElTag } from 'element-plus'
import type { ProfileModelSource } from '../../types/cliProfile'
import { MODEL_ID_PATTERN } from '../../utils/cliProfileNaming'
import AppIcon from '../AppIcon.vue'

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
  successMessage?: string | null
}>(), { errorMessage: null, successMessage: null })

const emit = defineEmits<{
  cancel: []
  add: [modelId: string]
  remove: [modelId: string]
  fetch: [useProxy: boolean]
  apply: [modelId: string]
  copy: [command: string]
}>()

const selectedModel = shallowRef('')
const modelDraft = shallowRef('')
const attempted = shallowRef(false)
const useProxy = shallowRef(false)
const copied = shallowRef(false)
const previousFocus = shallowRef<HTMLElement | null>(null)
let copyTimer: ReturnType<typeof setTimeout> | null = null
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

function clearCopyFeedback() {
  if (copyTimer !== null) {
    clearTimeout(copyTimer)
    copyTimer = null
  }
  copied.value = false
}

function resetDraft() {
  selectedModel.value = ''
  modelDraft.value = ''
  attempted.value = false
  useProxy.value = false
  clearCopyFeedback()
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
watch(() => props.currentModel, (model) => {
  if (model && selectedModel.value === model) {
    selectedModel.value = ''
    clearCopyFeedback()
  }
})
watch(selectedModel, clearCopyFeedback)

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

function copyCommand() {
  if (!commandPreview.value || props.busy) return
  emit('copy', commandPreview.value)
  clearCopyFeedback()
  copied.value = true
  copyTimer = setTimeout(() => {
    copyTimer = null
    copied.value = false
  }, 2000)
}
</script>

<template>
  <ElDialog
    class="cli-profile-model-dialog"
    :model-value="open"
    :title="`模型候选 · ${profileName}`"
    width="min(42rem, calc(100vw - 2rem))"
    top="min(6vh, 2.5rem)"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @update:model-value="handleModelValue"
  >
    <section v-if="open" class="model-dialog-content" :aria-busy="busy">
      <div class="default-model-bar">
        <div class="default-model-row">
          <span class="default-label">当前默认模型</span>
          <strong class="mono default-value">
            {{ modelSource === 'unavailable' ? '无法安全显示' : currentModel ?? '未设置' }}
          </strong>
          <ElTag v-if="modelSource === 'default'" type="info" effect="plain" size="small">继承默认配置</ElTag>
        </div>
        <p class="model-dialog-help">
          点击候选后的「应用到配置」可直接将该模型写入当前 Profile 的配置文件；选中后「复制命令」仅本次启动覆盖，不修改文件。
        </p>
      </div>

      <div v-if="errorMessage" class="model-dialog-error" role="alert">{{ errorMessage }}</div>
      <div v-if="successMessage" class="model-dialog-success" role="status">{{ successMessage }}</div>

      <form class="model-add-form" aria-label="手动添加模型候选" @submit.prevent="addModel">
        <label class="model-field">
          <span>手动添加模型 ID</span>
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
        <div class="section-head">
          <h3>模型候选</h3>
          <span v-if="candidates.length" class="candidate-count">{{ candidates.length }} 项可选</span>
        </div>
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
              <span class="candidate-name-wrap">
                <span
                  class="candidate-indicator"
                  :class="{ 'candidate-indicator--selected': selectedModel === candidate.id }"
                  aria-hidden="true"
                />
                <code>{{ candidate.id }}</code>
              </span>
              <span class="model-source-tags">
                <ElTag v-if="candidate.manual" type="info" effect="plain" size="small">手动</ElTag>
                <ElTag v-if="candidate.fetched" type="success" effect="plain" size="small">获取</ElTag>
              </span>
            </button>
            <div class="candidate-row-actions">
              <ElButton
                class="apply-model-button"
                type="primary"
                plain
                size="small"
                native-type="button"
                :aria-label="`将模型 ${candidate.id} 应用到 ${profileName} 配置`"
                :disabled="busy"
                @click="emit('apply', candidate.id)"
              >
                应用到配置
              </ElButton>
              <ElButton
                v-if="candidate.manual"
                class="remove-model-button"
                type="danger"
                plain
                size="small"
                native-type="button"
                :aria-label="`移除手动模型 ${candidate.id}`"
                :disabled="busy"
                @click="emit('remove', candidate.id)"
              >
                移除
              </ElButton>
            </div>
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
          size="small"
          :loading="busy"
          :disabled="busy"
          aria-label="获取模型列表"
          @click="emit('fetch', useProxy && networkProxyEnabled)"
        >
          获取模型列表
        </ElButton>
      </div>

      <div class="model-command-preview" :class="{ 'model-command-preview--ready': Boolean(commandPreview) }" aria-live="polite">
        <code v-if="commandPreview" class="command-code">{{ commandPreview }}</code>
        <span v-else class="command-placeholder">选择一个模型后即可复制带模型覆盖的启动命令。</span>
        <ElButton
          native-type="button"
          :type="copied ? 'success' : 'primary'"
          plain
          size="small"
          :disabled="busy || !commandPreview"
          aria-label="复制带模型的启动命令"
          @click="copyCommand"
        >
          <span class="btn-inner">
            <AppIcon :name="copied ? 'check' : 'copy'" :size="13" />
            <span>{{ copied ? '已复制' : '复制命令' }}</span>
          </span>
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
.model-candidate-section,
.default-model-bar {
  display: grid;
  gap: 0.7rem;
  min-width: 0;
}

.default-model-bar {
  gap: 0.3rem;
  padding: 0.6rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
}

.default-model-row,
.section-head,
.candidate-name-wrap,
.btn-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.4rem;
  min-width: 0;
}

.section-head {
  justify-content: space-between;
}

.default-label {
  font-size: 0.78rem;
  font-weight: 600;
  color: var(--text-tertiary);
}

.default-value {
  font-size: 0.85rem;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.model-dialog-help,
.model-empty,
.model-fetch-hint,
.command-placeholder {
  margin: 0;
  color: var(--text-secondary);
  font-size: 0.8rem;
  line-height: 1.5;
}

.model-dialog-error {
  padding: 0.55rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 0.82rem;
}

.model-dialog-success {
  padding: 0.55rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--success-border);
  background: var(--success-soft);
  color: var(--success);
  font-size: 0.82rem;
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
  color: var(--text-primary);
  font-size: 0.82rem;
  font-weight: 600;
}

.field-error {
  color: var(--danger);
  font-size: 0.78rem;
  font-weight: 400;
}

.model-candidate-section h3 {
  margin: 0;
  font-size: 0.88rem;
  font-weight: 650;
}

.candidate-count {
  font-size: 0.76rem;
  color: var(--text-tertiary);
}

.model-candidate-list {
  display: grid;
  gap: 0.42rem;
  max-height: 13.5rem;
  overflow-y: auto;
  margin: 0;
  padding: 0.1rem;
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
  padding: 0.4rem 0.65rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
  color: var(--text-primary);
  cursor: pointer;
  text-align: left;
  transition: border-color var(--transition-fast), background-color var(--transition-fast);
}

.model-candidate-select:hover:not(:disabled) {
  border-color: var(--border-strong);
  background: var(--surface-hover);
}

.model-candidate-select[aria-pressed='true'] {
  border-color: var(--accent);
  background: var(--accent-soft);
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 26%, transparent);
}

.candidate-indicator {
  width: 8px;
  height: 8px;
  border-radius: 999px;
  border: 1.5px solid var(--border-strong);
  flex-shrink: 0;
}

.candidate-indicator--selected {
  border-color: var(--accent);
  background: var(--accent);
}

.model-candidate-select code,
.command-code {
  overflow-wrap: anywhere;
  font-size: 0.82rem;
}

.candidate-row-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem;
  flex-shrink: 0;
}

.candidate-row-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

.apply-model-button,
.remove-model-button {
  min-height: 32px;
}

.model-fetch-row {
  padding: 0.5rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
}

.model-command-preview {
  padding: 0.55rem 0.7rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface-muted);
}

.model-command-preview--ready {
  border-color: var(--accent-border);
  background: var(--accent-soft);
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
