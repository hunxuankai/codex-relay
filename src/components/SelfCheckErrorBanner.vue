<script setup lang="ts">
import { ElAlert, ElButton } from 'element-plus'

defineProps<{
  errorCount: number
}>()

const emit = defineEmits<{
  viewDetails: []
}>()
</script>

<template>
  <section class="self-check-error-banner" aria-label="系统自检错误提示" role="alert">
    <ElAlert
      class="self-check-error-copy"
      type="error"
      :title="`系统自检发现 ${errorCount} 个错误项，建议及时核对配置。`"
      :closable="false"
      show-icon
      role="presentation"
    />
    <ElButton
      native-type="button"
      type="danger"
      size="small"
      class="self-check-error-action"
      aria-label="查看自检详情"
      @click="emit('viewDetails')"
    >
      查看自检详情
    </ElButton>
  </section>
</template>

<style scoped>
.self-check-error-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  border-bottom: 1px solid var(--danger-border);
  padding: 0.5rem 1rem;
  color: var(--danger);
  background: var(--danger-soft);
}

.self-check-error-copy {
  flex: 1;
  min-width: 0;
  padding: 0;
  background: transparent;
}

.self-check-error-action {
  flex: 0 0 auto;
}

@media (max-width: 640px) {
  .self-check-error-banner {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
