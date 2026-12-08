<script setup lang="ts">
import { ElTag } from 'element-plus'
import type { ProviderProfile } from '../types/provider'

withDefaults(defineProps<{
  provider: ProviderProfile
  showViewingState?: boolean
}>(), {
  showViewingState: false,
})
</script>

<template>
  <div class="provider-status" aria-label="Provider 状态">
    <ElTag v-if="provider.isActive" type="success" effect="dark" size="small" round>
      当前已生效
    </ElTag>
    <ElTag v-else-if="showViewingState" type="info" effect="plain" size="small" round>
      正在查看 · 未生效
    </ElTag>
    <ElTag
      :type="provider.configurationComplete ? 'success' : 'warning'"
      effect="plain"
      size="small"
      round
    >
      {{ provider.configurationComplete ? '配置完整' : '配置不完整' }}
    </ElTag>
    <ElTag v-if="!provider.isValid" type="danger" effect="plain" size="small" round>
      配置无效
    </ElTag>
  </div>
</template>

<style scoped>
.provider-status {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem;
}

.provider-status :deep(.el-tag) {
  height: auto;
  min-height: 1.45rem;
  font-weight: 600;
}
</style>
