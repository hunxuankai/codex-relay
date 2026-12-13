<script setup lang="ts">
import { computed, onBeforeUnmount, shallowRef } from 'vue'
import { ElButton, ElSegmented } from 'element-plus'
import type { ProviderProfile } from '../types/provider'
import AppIcon from './AppIcon.vue'

const props = defineProps<{
  provider: ProviderProfile
  busy: boolean
}>()

const emit = defineEmits<{
  select: [baseUrlId: string]
  manage: []
}>()

const copied = shallowRef(false)
let copyTimer: ReturnType<typeof setTimeout> | null = null

const options = computed(() =>
  props.provider.baseUrls.map((entry) => ({ label: entry.name, value: entry.id })),
)
const selectedEntry = computed(() =>
  props.provider.baseUrls.find((entry) => entry.id === props.provider.selectedBaseUrlId) ?? null,
)
const currentLabel = computed(() => {
  if (selectedEntry.value) return `当前地址：${selectedEntry.value.name}`
  if (props.provider.baseUrlStatus === 'external') return '当前使用外部地址'
  return '尚未选择受管地址'
})

function select(value: string | number | boolean) {
  if (typeof value === 'string') emit('select', value)
}

async function copyUrl() {
  if (!props.provider.baseUrl) return
  try {
    await navigator.clipboard.writeText(props.provider.baseUrl)
    copied.value = true
    if (copyTimer) clearTimeout(copyTimer)
    copyTimer = setTimeout(() => {
      copied.value = false
    }, 2000)
  } catch {
    copied.value = false
  }
}

onBeforeUnmount(() => {
  if (copyTimer) clearTimeout(copyTimer)
})
</script>

<template>
  <section class="provider-control" aria-label="Base URL 设置">
    <header class="control-header">
      <div class="control-meta">
        <h2 class="control-title">
          <span class="control-icon-badge" aria-hidden="true">
            <AppIcon name="globe" :size="14" />
          </span>
          <span>Base URL</span>
        </h2>
        <p class="current-label" role="status">{{ currentLabel }}</p>
      </div>
      <ElButton
        size="small"
        native-type="button"
        aria-label="管理 Base URL"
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
        :model-value="provider.selectedBaseUrlId ?? undefined"
        :options="options"
        :disabled="busy"
        aria-label="选择 Base URL"
        @change="select"
      />
      <p v-else class="empty-message">暂无受管地址，点击“管理”新增或纳管外部地址。</p>
    </div>

    <div class="actual-value">
      <code class="actual-url" :title="provider.baseUrl || '未设置'">{{ provider.baseUrl || '未设置' }}</code>
      <ElButton
        v-if="provider.baseUrl"
        text
        size="small"
        native-type="button"
        class="copy-url-button"
        :aria-label="copied ? '已复制 Base URL' : '复制当前 Base URL'"
        @click="copyUrl"
      >
        <AppIcon :name="copied ? 'check' : 'copy'" :size="14" />
      </ElButton>
    </div>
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
.empty-message {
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
.empty-message {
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

.actual-value {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.35rem;
  padding: 0.25rem 0.45rem;
  border-radius: var(--radius-sm);
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
  min-width: 0;
}

.actual-url {
  flex: 1;
  min-width: 0;
  font-size: 0.78rem;
  color: var(--text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.copy-url-button {
  flex: 0 0 auto;
  padding-inline: 0.35rem;
}
</style>
