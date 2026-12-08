<script setup lang="ts">
import { onBeforeUnmount, shallowRef, watch, type DeepReadonly } from 'vue'
import { ElButton, ElCard, ElOption, ElSelect, ElTag } from 'element-plus'
import type { SavedModelGroup } from '../../types/modelGroups'
import { formatLocalDateTime } from '../../utils/formatters'
import AppIcon from '../AppIcon.vue'

const props = defineProps<{ group: DeepReadonly<SavedModelGroup> }>()
const emit = defineEmits<{ copy: [name: string, model: string] }>()

const model = shallowRef('')
const copied = shallowRef(false)
let copyTimer: ReturnType<typeof setTimeout> | null = null

watch(
  () => props.group,
  (group) => {
    if (!group.models.includes(model.value)) model.value = group.initialModel
  },
  { immediate: true },
)

function handleCopy() {
  if (!model.value) return
  emit('copy', props.group.profileName, model.value)
  copied.value = true
  if (copyTimer) clearTimeout(copyTimer)
  copyTimer = setTimeout(() => {
    copied.value = false
  }, 2000)
}

onBeforeUnmount(() => {
  if (copyTimer) clearTimeout(copyTimer)
})
</script>

<template>
  <ElCard class="saved-model-group" :class="{ 'saved-model-group--stale': group.stale }" shadow="never">
    <header class="saved-head">
      <div class="saved-title">
        <h3>{{ group.profileName }}</h3>
        <ElTag size="small" effect="plain" :type="group.authMode === 'envKey' ? 'info' : 'primary'">
          {{ group.authMode === 'envKey' ? 'Windows 用户环境变量' : '配置内 Token' }}
        </ElTag>
      </div>
      <ElTag size="small" :type="group.stale ? 'warning' : 'success'" effect="plain" round>
        {{ group.stale ? '来源已变更 · 请重新获取' : '已应用' }}
      </ElTag>
    </header>

    <p class="saved-meta">
      Key：<strong>{{ group.keyName ?? '尚未关联' }}</strong> · {{ group.models.length }} 个模型 · 上次获取：{{ formatLocalDateTime(group.fetchedAt) }}
    </p>
    <p v-if="group.stale" class="stale-hint" role="note">
      源地址、Key 或认证目标已变化，启动命令已暂时禁用；请重新获取模型并应用。
    </p>

    <div class="saved-actions">
      <ElSelect
        v-model="model"
        filterable
        :disabled="group.stale"
        :aria-label="`选择 ${group.profileName} 的命令模型`"
      >
        <ElOption v-for="item in group.models" :key="item" :value="item" :label="item" />
      </ElSelect>
      <ElButton
        native-type="button"
        type="primary"
        plain
        :disabled="group.stale || !model"
        :title="group.stale ? '来源已变更，请先重新获取模型后再复制' : undefined"
        :aria-label="`复制分组 ${group.profileName} 的启动命令`"
        @click="handleCopy"
      >
        <span class="btn-inner">
          <AppIcon :name="copied ? 'check' : 'copy'" :size="14" />
          <span>{{ copied ? '已复制' : '复制启动命令' }}</span>
        </span>
      </ElButton>
    </div>
  </ElCard>
</template>

<style scoped>
.saved-model-group :deep(.el-card__body) {
  display: grid;
  gap: 0.5rem;
  padding: 0.8rem 0.95rem;
}

.saved-model-group--stale {
  border-color: var(--warning-border);
}

.saved-head,
.saved-title,
.saved-actions,
.btn-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.saved-head {
  justify-content: space-between;
}

.saved-actions :deep(.el-select) {
  flex: 1;
  min-width: 11rem;
}

h3,
p {
  margin: 0;
}

h3 {
  font-size: 0.94rem;
  font-weight: 650;
}

.saved-meta {
  font-size: 0.8rem;
  color: var(--text-secondary);
}

.saved-meta strong {
  color: var(--text-primary);
}

.stale-hint {
  font-size: 0.79rem;
  color: var(--warning);
}
</style>
