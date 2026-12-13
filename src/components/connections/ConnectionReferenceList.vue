<script setup lang="ts">
import { ElButton } from 'element-plus'
import type { ConnectionReferenceState } from '../../types/connection'
import { referenceReason } from '../../utils/connectionReferences'

export interface ConnectionReferenceListItem {
  scope: 'global' | 'cli'
  target: string
  label: string
  state?: ConnectionReferenceState
}

defineProps<{
  items: readonly ConnectionReferenceListItem[]
  busy: boolean
}>()

const emit = defineEmits<{
  locate: [scope: 'global' | 'cli', target: string]
  repair: [state: ConnectionReferenceState]
}>()

function isMatched(item: ConnectionReferenceListItem): boolean {
  return item.state?.status === 'matched'
}

function canRepair(item: ConnectionReferenceListItem): item is ConnectionReferenceListItem & { state: ConnectionReferenceState } {
  return Boolean(item.state && (item.state.status === 'missingTarget' || item.state.status === 'modified'))
}

function statusTone(item: ConnectionReferenceListItem): 'matched' | 'missing' | 'warning' {
  if (item.state?.status === 'matched') return 'matched'
  if (item.state?.status === 'missingTarget') return 'missing'
  return 'warning'
}

function reasonSummary(item: ConnectionReferenceListItem): string {
  if (!item.state || item.state.status === 'matched' || !item.state.reasons.length) return ''
  return item.state.reasons.map(referenceReason).join(' ')
}
</script>

<template>
  <ul v-if="items.length > 0" class="ref-list" aria-label="已登记关联列表">
    <li
      v-for="item in items"
      :key="`${item.scope}-${item.target}`"
      class="ref-row"
      :class="{
        'ref-row--attention': !isMatched(item),
        'ref-row--missing': item.state?.status === 'missingTarget',
      }"
    >
      <div class="ref-main">
        <div class="ref-title-line">
          <span
            class="ref-status-dot"
            :class="`ref-status-dot--${statusTone(item)}`"
            aria-hidden="true"
          />
          <span class="ref-label">{{ item.label }}</span>
        </div>
        <p v-if="reasonSummary(item)" class="ref-reason">
          {{ reasonSummary(item) }}
        </p>
      </div>

      <div class="ref-action">
        <ElButton
          v-if="isMatched(item)"
          text
          type="primary"
          size="small"
          native-type="button"
          :disabled="busy"
          :aria-label="`定位 ${item.scope === 'global' ? '全局' : 'CLI'} ${item.target}`"
          @click="emit('locate', item.scope, item.target)"
        >
          定位目标
        </ElButton>
        <ElButton
          v-else-if="canRepair(item)"
          :type="item.state.status === 'missingTarget' ? 'danger' : 'warning'"
          plain
          size="small"
          native-type="button"
          :disabled="busy"
          :aria-label="`处理 ${item.scope === 'global' ? '全局' : 'CLI'} ${item.target} 的关联`"
          @click="emit('repair', item.state)"
        >
          {{ item.state.status === 'missingTarget' ? '清理此记录' : '处理关联' }}
        </ElButton>
      </div>
    </li>
  </ul>
  <p v-else class="unref-text">暂未被全局配置或 CLI Profiles 引用，可安全删除。</p>
</template>

<style scoped>
.ref-list {
  display: grid;
  gap: 0.4rem;
  margin: 0;
  padding: 0;
  list-style: none;
  min-width: 0;
}

.ref-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.35rem 0.6rem;
  padding: 0.45rem 0.6rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
  min-width: 0;
  transition: border-color var(--transition-fast), background-color var(--transition-fast);
}

.ref-row--attention {
  border-color: var(--warning-border);
  background: var(--warning-soft);
}

.ref-row--missing {
  border-color: var(--danger-border);
  background: var(--danger-soft);
}

.ref-main {
  display: grid;
  gap: 0.18rem;
  flex: 1 1 11rem;
  min-width: 0;
}

.ref-title-line {
  display: flex;
  align-items: baseline;
  gap: 0.42rem;
  min-width: 0;
}

.ref-status-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  flex-shrink: 0;
  transform: translateY(-1px);
}

.ref-status-dot--matched {
  background: var(--success);
}

.ref-status-dot--warning {
  background: var(--warning);
}

.ref-status-dot--missing {
  background: var(--danger);
}

.ref-label {
  font-size: 0.8rem;
  font-weight: 550;
  color: var(--text-primary);
  line-height: 1.4;
  overflow-wrap: anywhere;
  min-width: 0;
}

.ref-reason {
  margin: 0;
  padding-left: 0.85rem;
  font-size: 0.76rem;
  color: var(--text-secondary);
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.ref-action {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  margin-left: auto;
}

.unref-text {
  margin: 0;
  padding: 0.45rem 0.6rem;
  border-radius: var(--radius-md);
  border: 1px dashed var(--border);
  background: var(--surface-muted);
  font-size: 0.78rem;
  color: var(--text-tertiary);
}
</style>
