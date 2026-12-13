<script setup lang="ts">
import { shallowRef } from 'vue'
import { ElButton, ElCard, ElEmpty } from 'element-plus'
import type { ProviderProfile } from '../types/provider'
import AppIcon from './AppIcon.vue'
import ProviderStatus from './ProviderStatus.vue'

const props = defineProps<{
  providers: readonly ProviderProfile[]
  selectedProviderId: string | null
  busy: boolean
}>()

const emit = defineEmits<{
  create: []
  select: [providerId: string]
  edit: [providerId: string]
  use: [providerId: string]
  delete: [providerId: string]
  reorder: [providerIds: string[]]
}>()

const draggedProviderId = shallowRef<string | null>(null)
const dropTargetId = shallowRef<string | null>(null)
const reorderAnnouncement = shallowRef('')

function resetDrag() {
  draggedProviderId.value = null
  dropTargetId.value = null
}

function startDrag(event: DragEvent, providerId: string) {
  if (props.busy || props.providers.length < 2) {
    event.preventDefault()
    return
  }
  draggedProviderId.value = providerId
  dropTargetId.value = providerId
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', providerId)
  }
}

function allowDrop(event: DragEvent, providerId: string) {
  if (props.busy || !draggedProviderId.value) return
  event.preventDefault()
  dropTargetId.value = providerId
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
}

function emitMovedOrder(sourceProviderId: string, targetIndex: number) {
  const providerIds = props.providers.map((provider) => provider.id)
  const sourceIndex = providerIds.indexOf(sourceProviderId)
  if (
    sourceIndex < 0 ||
    targetIndex < 0 ||
    targetIndex >= providerIds.length ||
    sourceIndex === targetIndex
  ) {
    resetDrag()
    return
  }

  const movedProvider = props.providers[sourceIndex]
  const [movedProviderId] = providerIds.splice(sourceIndex, 1)
  if (!movedProviderId) {
    resetDrag()
    return
  }
  providerIds.splice(targetIndex, 0, movedProviderId)
  resetDrag()
  reorderAnnouncement.value = `已将「${movedProvider?.name ?? movedProviderId}」移动到第 ${targetIndex + 1} 位`
  emit('reorder', providerIds)
}

function dropProvider(event: DragEvent, targetProviderId: string) {
  if (props.busy) {
    resetDrag()
    return
  }
  event.preventDefault()
  const sourceProviderId = draggedProviderId.value
  const providerIds = props.providers.map((provider) => provider.id)
  const targetIndex = providerIds.indexOf(targetProviderId)
  if (!sourceProviderId || targetIndex < 0) {
    resetDrag()
    return
  }
  emitMovedOrder(sourceProviderId, targetIndex)
}

function moveProviderBy(providerId: string, offset: -1 | 1) {
  if (props.busy) return
  const sourceIndex = props.providers.findIndex((provider) => provider.id === providerId)
  emitMovedOrder(providerId, sourceIndex + offset)
}

function useDisabledReason(provider: ProviderProfile): string | undefined {
  if (props.busy) return '操作进行中'
  if (provider.isActive) return '已为当前生效 Provider'
  if (!provider.isValid) return provider.validationMessage ?? '配置无效，请先修复'
  if (!provider.configurationComplete) return provider.disabledReason ?? '配置不完整，请先补齐地址、密钥和模型'
  return undefined
}

function deleteDisabledReason(provider: ProviderProfile): string | undefined {
  if (props.busy) return '操作进行中'
  if (provider.isActive) return '当前生效的 Provider 不能直接删除，请先切换到其他项'
  return undefined
}
</script>

<template>
  <section class="provider-list" aria-label="Provider 列表">
    <header class="provider-list-header">
      <div class="list-heading">
        <h2 class="provider-list-title">全局配置</h2>
        <span class="list-count">{{ providers.length }} 项</span>
      </div>
      <ElButton
        class="primary-button"
        type="primary"
        size="small"
        native-type="button"
        aria-label="新增 Provider"
        :disabled="busy"
        @click="emit('create')"
      >
        <span class="button-with-icon">
          <AppIcon name="plus" :size="14" />
          <span>新增</span>
        </span>
      </ElButton>
    </header>

    <p v-if="providers.length > 1" class="reorder-hint">
      拖动左侧手柄或聚焦后按 ↑/↓ 调整显示顺序
    </p>
    <span class="sr-only" role="status" aria-live="polite">{{ reorderAnnouncement }}</span>

    <ElEmpty v-if="providers.length === 0" class="empty-state" description="还没有全局 Provider，点击“新增”创建第一份配置。" :image-size="56" />
    <ul v-else class="provider-items">
      <li
        v-for="provider in providers"
        :key="provider.id"
        :data-provider-id="provider.id"
        :class="{
          'provider-item-dragging': draggedProviderId === provider.id,
          'provider-item-drop-target': dropTargetId === provider.id && draggedProviderId !== provider.id,
        }"
        @dragover="allowDrop($event, provider.id)"
        @drop="dropProvider($event, provider.id)"
      >
        <ElCard
          class="provider-card"
          :class="{
            selected: selectedProviderId === provider.id,
            active: provider.isActive,
          }"
          shadow="never"
        >
          <div class="provider-card-heading">
            <ElButton
              class="provider-drag-handle"
              text
              size="small"
              native-type="button"
              :aria-label="`拖动 ${provider.name} 排序`"
              :title="`拖动或使用上下方向键调整「${provider.name}」顺序`"
              :disabled="busy || providers.length < 2"
              :draggable="!busy && providers.length > 1"
              @dragstart="startDrag($event, provider.id)"
              @dragend="resetDrag"
              @keydown.up.prevent="moveProviderBy(provider.id, -1)"
              @keydown.down.prevent="moveProviderBy(provider.id, 1)"
              @click.prevent
            >
              <span class="drag-glyph" aria-hidden="true">⠿</span>
            </ElButton>
            <ElButton
              class="provider-select"
              text
              native-type="button"
              :aria-label="`选择 ${provider.name}`"
              :aria-current="selectedProviderId === provider.id ? 'true' : undefined"
              @click="emit('select', provider.id)"
            >
              <span class="provider-select-content">
                <span class="provider-name" :title="provider.name">{{ provider.name }}</span>
                <span class="provider-id mono">{{ provider.id }} · {{ provider.wireApi }}</span>
              </span>
            </ElButton>
          </div>

          <ProviderStatus :provider="provider" />

          <dl class="provider-details">
            <div class="detail-row">
              <dt>地址</dt>
              <dd class="mono truncate-text" :title="provider.baseUrl || '未设置'">
                {{ provider.baseUrl || '未设置' }}
              </dd>
            </div>
            <div class="detail-row">
              <dt>模型</dt>
              <dd class="model-summary">
                <span class="mono truncate-text">
                  {{
                    provider.selectedModel ||
                    (provider.preferenceConfigured === false ? '模型偏好未配置' : '未指定（切换时保留现有模型）')
                  }}
                </span>
                <span v-if="provider.fastEnabled" class="fast-chip">Fast</span>
              </dd>
            </div>
          </dl>

          <p v-if="provider.validationMessage" class="validation-message" role="note">
            {{ provider.validationMessage }}
          </p>

          <div class="provider-actions">
            <ElButton
              size="small"
              native-type="button"
              :aria-label="`编辑 ${provider.name}`"
              :disabled="busy"
              @click="emit('edit', provider.id)"
            >
              编辑
            </ElButton>
            <ElButton
              type="primary"
              size="small"
              native-type="button"
              :aria-label="`使用 ${provider.name}`"
              :title="useDisabledReason(provider)"
              :disabled="busy || provider.isActive || !provider.isValid || !provider.configurationComplete"
              @click="emit('use', provider.id)"
            >
              {{ provider.isActive ? '生效中' : '使用' }}
            </ElButton>
            <ElButton
              type="danger"
              plain
              size="small"
              native-type="button"
              :aria-label="`删除 ${provider.name}`"
              :title="deleteDisabledReason(provider)"
              :disabled="busy || provider.isActive"
              @click="emit('delete', provider.id)"
            >
              删除
            </ElButton>
          </div>
        </ElCard>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.provider-list {
  display: grid;
  align-content: start;
  gap: 0.6rem;
}

.provider-list-header,
.list-heading,
.provider-actions,
.provider-select,
.provider-card-heading,
.button-with-icon,
.model-summary {
  display: flex;
  align-items: center;
}

.provider-list-header {
  justify-content: space-between;
  gap: 0.5rem;
}

.list-heading {
  gap: 0.45rem;
  min-width: 0;
}

.provider-list-header :deep(.el-button) {
  flex: 0 0 auto;
  width: auto;
}

.provider-list-title {
  margin: 0;
  font-size: 1rem;
  font-weight: 700;
  color: var(--text-primary);
}

.list-count {
  padding: 0.05rem 0.45rem;
  border-radius: 999px;
  background: var(--surface);
  border: 1px solid var(--border);
  font-size: 0.74rem;
  color: var(--text-secondary);
}

.button-with-icon {
  gap: 0.3rem;
}

.reorder-hint {
  margin: 0;
  font-size: 0.76rem;
  color: var(--text-tertiary);
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.provider-items {
  display: grid;
  gap: 0.55rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.provider-card-heading {
  gap: 0.25rem;
  min-width: 0;
}

.provider-drag-handle {
  flex: 0 0 36px;
  width: 36px;
  padding-inline: 0;
  cursor: grab;
  font-size: 1rem;
}

.drag-glyph {
  color: var(--text-tertiary);
}

.provider-drag-handle:active {
  cursor: grabbing;
}

.provider-item-dragging {
  opacity: 0.52;
}

.provider-item-drop-target .provider-card {
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 44%, transparent);
}

.provider-card {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  transition: border-color var(--transition-fast), background-color var(--transition-fast), box-shadow var(--transition-fast);
}

.provider-card:hover {
  border-color: var(--border-strong);
  box-shadow: var(--shadow-card-hover);
}

.provider-card.active {
  border-left: 3px solid var(--success);
}

.provider-card :deep(.el-card__body) {
  display: grid;
  gap: 0.45rem;
  padding: 0.7rem 0.75rem;
}

.provider-card.selected {
  border-color: var(--accent);
  background: var(--accent-soft);
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 26%, transparent);
}

.provider-select {
  flex: 1 1 auto;
  min-width: 0;
  width: 100%;
  justify-content: stretch;
  border: 0;
  padding: 0 0.2rem;
  text-align: left;
}

:deep(.provider-select > span) {
  display: block;
  width: 100%;
  min-width: 0;
}

.provider-select-content {
  display: grid;
  gap: 0.08rem;
  width: 100%;
  min-width: 0;
}

.provider-name {
  min-width: 0;
  font-size: 0.9rem;
  font-weight: 650;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.provider-id {
  min-width: 0;
  font-size: 0.72rem;
  color: var(--text-tertiary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.provider-details {
  display: grid;
  gap: 0.2rem;
  margin: 0;
  font-size: 0.81rem;
}

.detail-row {
  display: grid;
  grid-template-columns: 2.6rem minmax(0, 1fr);
  align-items: center;
  gap: 0.35rem;
}

.provider-details dt {
  color: var(--text-tertiary);
  font-size: 0.75rem;
}

.provider-details dd {
  margin: 0;
  min-width: 0;
  color: var(--text-secondary);
}

.truncate-text {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.model-summary {
  gap: 0.35rem;
  min-width: 0;
}

.fast-chip {
  flex: 0 0 auto;
  padding: 0.02rem 0.38rem;
  border-radius: 4px;
  font-size: 0.7rem;
  font-weight: 700;
  color: var(--accent-strong);
  background: var(--accent-soft);
  border: 1px solid var(--accent-border);
}

.validation-message {
  margin: 0;
  font-size: 0.8rem;
  color: var(--danger);
}

.provider-actions {
  flex-wrap: wrap;
  gap: 0.35rem;
  padding-top: 0.1rem;
}

.primary-button {
  font-weight: 600;
}

.empty-state {
  color: var(--text-secondary);
}
</style>
