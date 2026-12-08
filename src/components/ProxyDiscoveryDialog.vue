<script setup lang="ts">
import { nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElDialog, ElEmpty, ElRadio, ElRadioGroup } from 'element-plus'

const props = defineProps<{
  open: boolean
  candidates: readonly string[]
  selected: string | null
  busy?: boolean
}>()

const emit = defineEmits<{
  select: [proxy: string]
  confirm: []
  cancel: []
}>()

const previousFocus = shallowRef<HTMLElement | null>(null)
let unmounted = false

watch(
  () => props.open,
  async (open) => {
    if (open) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      return
    }
    await nextTick()
    if (!unmounted && previousFocus.value?.isConnected) {
      previousFocus.value.focus()
    }
    previousFocus.value = null
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  unmounted = true
  previousFocus.value = null
})

function handleModelValue(value: boolean) {
  if (!value && props.open && !props.busy) emit('cancel')
}
</script>

<template>
  <ElDialog
    class="proxy-dialog"
    :model-value="open"
    title="本机代理检测结果"
    width="min(32rem, calc(100vw - 2rem))"
    :show-close="false"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    destroy-on-close
    @update:model-value="handleModelValue"
  >
    <fieldset v-if="candidates.length" class="proxy-options">
      <legend>选择要启用的本机代理</legend>
      <ElRadioGroup
        :model-value="selected ?? undefined"
        aria-label="选择要启用的代理"
        @change="emit('select', String($event))"
      >
        <ElRadio v-for="candidate in candidates" :key="candidate" :value="candidate" border>
          <code class="mono candidate-url">{{ candidate }}</code>
        </ElRadio>
      </ElRadioGroup>
    </fieldset>
    <ElEmpty v-else description="未检测到可用于访问更新源的本机代理，请确认代理软件已启动或手动填写地址。" :image-size="56" />
    <template #footer>
      <div class="dialog-actions">
        <ElButton native-type="button" :disabled="busy" @click="emit('cancel')">关闭</ElButton>
        <ElButton
          v-if="candidates.length"
          data-action="apply-proxy"
          type="primary"
          native-type="button"
          :loading="busy"
          :disabled="busy || !selected"
          @click="emit('confirm')"
        >
          一键填入并启用
        </ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
.proxy-options {
  display: grid;
  gap: 0.65rem;
  border: 0;
  margin: 0;
  padding: 0;
}

.proxy-options legend {
  font-size: 0.85rem;
  font-weight: 600;
  margin-bottom: 0.45rem;
}

.proxy-options :deep(.el-radio-group) {
  display: grid;
  gap: 0.55rem;
}

.proxy-options :deep(.el-radio) {
  width: 100%;
  height: auto;
  min-height: 36px;
  padding-block: 0.45rem;
  margin-right: 0;
  white-space: normal;
}

.candidate-url {
  overflow-wrap: anywhere;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.6rem;
}
</style>
