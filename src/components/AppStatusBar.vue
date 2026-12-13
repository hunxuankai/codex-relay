<script setup lang="ts">
import { computed } from 'vue'
import { ElButton } from 'element-plus'
import type { HealthLevel } from '../types/health'
import AppIcon from './AppIcon.vue'

const props = defineProps<{
  configDirectory: string | null
  activeProviderName: string | null
  operationText: string
  healthLevel: HealthLevel | null
  healthLabel: string
}>()

const emit = defineEmits<{
  openDirectory: []
  openHealth: []
}>()

const healthPillClass = computed(() => ({
  'status-pill': true,
  'status-pill--normal': props.healthLevel === 'normal',
  'status-pill--warning': props.healthLevel === 'warning',
  'status-pill--error': props.healthLevel === 'error',
}))
</script>

<template>
  <footer class="status-bar" aria-label="应用状态" aria-live="polite" role="status">
    <div class="status-cluster">
      <span class="status-pill status-pill--provider" :title="`当前生效 Provider：${activeProviderName ?? '未设置'}`">
        <span class="status-dot" :class="activeProviderName ? 'status-dot--active' : 'status-dot--idle'" aria-hidden="true" />
        <span class="status-key">当前生效</span>
        <strong class="status-value">{{ activeProviderName ?? '未设置' }}</strong>
      </span>

      <button
        type="button"
        :class="healthPillClass"
        aria-label="查看系统自检状态"
        @click="emit('openHealth')"
      >
        <AppIcon name="health" :size="13" />
        <span>自检：{{ healthLabel }}</span>
      </button>

      <span class="status-operation" :title="operationText">
        {{ operationText }}
      </span>
    </div>

    <div class="status-right">
      <span v-if="configDirectory" class="status-path mono" :title="configDirectory">
        {{ configDirectory }}
      </span>
      <ElButton
        text
        size="small"
        native-type="button"
        class="status-dir-button"
        aria-label="打开 Codex 配置目录"
        @click="emit('openDirectory')"
      >
        <span class="status-dir-content">
          <AppIcon name="folder" :size="14" />
          <span>打开目录</span>
        </span>
      </ElButton>
    </div>
  </footer>
</template>

<style scoped>
.status-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  border-top: 1px solid var(--border);
  padding: 0.34rem 0.95rem;
  font-size: 0.8rem;
  background: var(--surface);
  color: var(--text-secondary);
  min-width: 0;
}

.status-cluster,
.status-right {
  display: flex;
  align-items: center;
  gap: 0.55rem;
  min-width: 0;
}

.status-cluster {
  flex: 1;
}

.status-pill {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  padding: 0.16rem 0.5rem;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--surface-muted);
  color: var(--text-primary);
  font-size: 0.78rem;
  white-space: nowrap;
  flex-shrink: 0;
}

button.status-pill {
  cursor: pointer;
  min-height: 28px;
  transition: background-color var(--transition-fast), border-color var(--transition-fast);
}

button.status-pill:hover {
  border-color: var(--border-strong);
  background: var(--surface-hover);
}

.status-pill--normal {
  border-color: var(--success-border);
  background: var(--success-soft);
  color: var(--success);
}

.status-pill--warning {
  border-color: var(--warning-border);
  background: var(--warning-soft);
  color: var(--warning);
}

.status-pill--error {
  border-color: var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
}

.status-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  flex-shrink: 0;
}

.status-dot--active {
  background: var(--success);
}

.status-dot--idle {
  background: var(--text-tertiary);
}

.status-key {
  color: var(--text-secondary);
}

.status-value {
  font-weight: 600;
  max-width: 11rem;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status-operation {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
  color: var(--text-secondary);
}

.status-path {
  max-width: 15rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.75rem;
  color: var(--text-tertiary);
}

.status-dir-button {
  flex-shrink: 0;
}

.status-dir-content {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
}

@media (max-width: 960px) {
  .status-path {
    display: none;
  }
}

@media (max-width: 640px) {
  .status-bar {
    flex-wrap: wrap;
    padding: 0.45rem 0.75rem;
  }

  .status-cluster {
    flex-wrap: wrap;
  }

  .status-operation {
    flex-basis: 100%;
    white-space: normal;
  }
}
</style>
