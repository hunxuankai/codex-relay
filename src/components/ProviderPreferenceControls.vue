<script setup lang="ts">
import { computed } from 'vue'
import { ElButton, ElSegmented, ElSwitch } from 'element-plus'
import type { ModelCatalogItem, ProviderProfile } from '../types/provider'
import AppIcon from './AppIcon.vue'

const props = defineProps<{
  provider: ProviderProfile
  modelCatalog: readonly ModelCatalogItem[]
  busy: boolean
}>()

const emit = defineEmits<{
  select: [model: string, reasoningEffort: string]
  'update-fast': [enabled: boolean]
  configure: []
}>()

const selectedCatalogModel = computed(() =>
  props.modelCatalog.find((model) => model.id === props.provider.selectedModel),
)
const reasoningOptions = computed(() => selectedCatalogModel.value?.reasoningEfforts ?? [])
const fastSupported = computed(() => selectedCatalogModel.value?.supportsFast === true)
const displayedFastEnabled = computed(() => fastSupported.value && props.provider.fastEnabled)
const fastDescription = computed(() =>
  fastSupported.value
    ? 'Fast 使用 priority 服务层，可能产生额外费用。'
    : `${props.provider.selectedModel ?? '当前模型'} 不支持 Fast，Fast 保持关闭。`,
)
const selectedEffort = computed(() =>
  props.provider.selectedModel
    ? props.provider.reasoningEfforts?.[props.provider.selectedModel]
    : undefined,
)

function selectModel(value: string | number | boolean) {
  const model = String(value)
  const entry = props.modelCatalog.find((item) => item.id === model)
  if (!entry) return
  const effort = props.provider.reasoningEfforts?.[model] ?? entry.defaultReasoningEffort
  emit('select', model, effort)
}

function selectReasoningEffort(value: string | number | boolean) {
  if (!props.provider.selectedModel) return
  emit('select', props.provider.selectedModel, String(value))
}

function updateFast(value: string | number | boolean) {
  if (fastSupported.value && typeof value === 'boolean') emit('update-fast', value)
}
</script>

<template>
  <section class="preference-controls" aria-label="Provider 模型偏好">
    <template v-if="provider.preferenceConfigured && provider.selectedModel">
      <div class="preference-grid">
        <div class="preference-field">
          <span class="preference-label">模型</span>
          <div class="segmented-wrap">
            <ElSegmented
              size="small"
              :model-value="provider.selectedModel"
              :options="[...(provider.models ?? [])]"
              :disabled="busy"
              aria-label="模型"
              @change="selectModel"
            />
          </div>
        </div>

        <div v-if="reasoningOptions.length > 0" class="preference-field">
          <span class="preference-label">推理强度</span>
          <div class="segmented-wrap">
            <ElSegmented
              size="small"
              :model-value="selectedEffort"
              :options="[...reasoningOptions]"
              :disabled="busy"
              aria-label="推理强度"
              @change="selectReasoningEffort"
            />
          </div>
        </div>
      </div>

      <div class="fast-row">
        <div class="fast-meta">
          <span class="fast-title">
            <AppIcon name="spark" :size="14" />
            <span>Fast 模式</span>
          </span>
          <p id="provider-fast-description" class="fast-description">
            {{ fastDescription }}
          </p>
        </div>
        <ElSwitch
          :model-value="displayedFastEnabled"
          :disabled="busy || !fastSupported"
          aria-label="Fast"
          aria-describedby="provider-fast-description"
          @change="updateFast"
        />
      </div>

      <p class="preference-hint" :class="provider.isActive ? 'preference-hint--active' : 'preference-hint--staged'">
        {{
          provider.isActive
            ? '修改后立即写入当前 Codex 配置；请重启 Codex 后生效。'
            : '这里只保存偏好，将在应用此 Provider 时生效。'
        }}
      </p>
    </template>
    <div v-else class="preference-missing" role="note">
      <p>模型偏好未配置，完成配置前不能应用或测试此 Provider。</p>
      <ElButton type="primary" plain size="small" native-type="button" :disabled="busy" @click="emit('configure')">
        编辑并配置模型
      </ElButton>
    </div>
  </section>
</template>

<style scoped>
.preference-controls {
  display: grid;
  gap: 0.65rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 0.78rem 0.9rem;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  min-width: 0;
}

.preference-grid {
  display: grid;
  gap: 0.6rem;
  min-width: 0;
}

.preference-field {
  display: grid;
  gap: 0.35rem;
  min-width: 0;
}

.preference-label {
  color: var(--text-secondary);
  font-size: 0.8rem;
  font-weight: 650;
}

.segmented-wrap {
  min-width: 0;
  overflow-x: auto;
  padding-bottom: 0.15rem;
}

.segmented-wrap :deep(.el-segmented) {
  width: max-content;
  min-height: 2rem;
}

.fast-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.85rem;
  padding-top: 0.55rem;
  border-top: 1px solid var(--border-subtle);
}

.fast-meta {
  display: grid;
  gap: 0.15rem;
  min-width: 0;
}

.fast-title {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
  font-size: 0.86rem;
  font-weight: 650;
  color: var(--text-primary);
}

.fast-description,
.preference-hint,
.preference-missing p {
  margin: 0;
  font-size: 0.8rem;
  color: var(--text-secondary);
}

.preference-hint {
  padding: 0.4rem 0.6rem;
  border-radius: var(--radius-sm);
  line-height: 1.45;
}

.preference-hint--active {
  background: var(--warning-soft);
  border: 1px solid var(--warning-border);
  color: var(--warning);
}

.preference-hint--staged {
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
  color: var(--text-secondary);
}

.preference-missing {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
}
</style>
