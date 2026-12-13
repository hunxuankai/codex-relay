<script setup lang="ts">
import { computed } from 'vue'
import { ElButton, ElSegmented } from 'element-plus'
import type { ProviderProfile } from '../types/provider'
import AppIcon from './AppIcon.vue'

const props = defineProps<{
  provider: ProviderProfile
  busy: boolean
}>()

const emit = defineEmits<{
  select: [apiKeyId: string]
  manage: []
}>()

const options = computed(() =>
  props.provider.apiKeys.map((entry) => ({ label: entry.name, value: entry.id })),
)
const selectedEntry = computed(() =>
  props.provider.apiKeys.find((entry) => entry.id === props.provider.selectedApiKeyId) ?? null,
)
const currentLabel = computed(() => {
  if (selectedEntry.value) return `当前密钥：${selectedEntry.value.name}`
  if (props.provider.apiKeyStatus === 'external') return '当前使用外部密钥'
  return '尚未配置受管密钥'
})
const credentialAlert = computed(() => {
  if (props.provider.disabledReason) return props.provider.disabledReason
  if (props.provider.apiKeyStatus === 'missing') return '缺少受管 API Key。'
  if (props.provider.apiKeyStatus === 'external') return '检测到外部密钥，可通过下方入口命名导入。'
  return null
})

function select(value: string | number | boolean) {
  if (typeof value === 'string') emit('select', value)
}
</script>

<template>
  <section class="provider-control" aria-label="API Key 设置">
    <header class="control-header">
      <div class="control-meta">
        <h2 class="control-title">
          <span class="control-icon-badge" aria-hidden="true">
            <AppIcon name="key" :size="14" />
          </span>
          <span>API Key</span>
        </h2>
        <p class="current-label" role="status">{{ currentLabel }}</p>
      </div>
      <ElButton
        size="small"
        native-type="button"
        aria-label="管理 API Key"
        :disabled="busy"
        @click="emit('manage')"
      >
        管理
      </ElButton>
    </header>

    <div class="segmented-scroll" role="group">
      <ElSegmented
        v-if="options.length > 0"
        size="small"
        :model-value="provider.selectedApiKeyId ?? undefined"
        :options="options"
        :disabled="busy"
        aria-label="选择 API Key"
        @change="select"
      />
      <p v-else class="empty-message">暂无受管密钥，点击“管理”新增。</p>
    </div>

    <p v-if="credentialAlert" class="disabled-reason" role="note">
      {{ credentialAlert }}
    </p>
    <p v-else-if="provider.disabledReason" class="disabled-reason" role="note">
      {{ provider.disabledReason }}
    </p>
    <p class="secret-note">明文仅在打开“管理”窗口时临时载入，关闭即清空。</p>
  </section>
</template>

<style scoped>
.provider-control {
  display: grid;
  align-content: start;
  gap: 0.5rem;
  min-width: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 0.75rem 0.85rem;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.control-icon-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  flex-shrink: 0;
}

.control-header {
  display: flex;
  align-items: start;
  justify-content: space-between;
  gap: 0.6rem;
}

.control-meta {
  display: grid;
  gap: 0.12rem;
  min-width: 0;
}

.control-header :deep(.el-button) {
  flex: 0 0 auto;
  width: auto;
}

.control-title,
.current-label,
.empty-message,
.disabled-reason,
.secret-note {
  margin: 0;
}

.control-title {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  font-size: 0.9rem;
  font-weight: 650;
  color: var(--text-primary);
}

.current-label,
.empty-message,
.secret-note {
  color: var(--text-secondary);
  font-size: 0.78rem;
}

.segmented-scroll {
  min-width: 0;
  overflow-x: auto;
  padding-bottom: 0.15rem;
}

.segmented-scroll :deep(.el-segmented) {
  width: max-content;
  min-height: 2rem;
}

.disabled-reason {
  color: var(--warning);
  font-size: 0.8rem;
  font-weight: 500;
}
</style>
