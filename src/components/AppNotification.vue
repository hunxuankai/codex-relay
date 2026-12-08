<script setup lang="ts">
import { ElAlert } from 'element-plus'
import { onBeforeUnmount, shallowRef, watch } from 'vue'

const SUCCESS_DISMISS_DELAY_MS = 5_000

const props = withDefaults(defineProps<{
  message: string | null
  level: 'success' | 'error'
  messageId?: number
}>(), {
  messageId: 0,
})

const visible = shallowRef(false)
let dismissTimer: ReturnType<typeof setTimeout> | null = null

function clearDismissTimer() {
  if (dismissTimer !== null) {
    clearTimeout(dismissTimer)
    dismissTimer = null
  }
}

function scheduleSuccessDismiss() {
  clearDismissTimer()
  if (!props.message || props.level !== 'success') return
  dismissTimer = setTimeout(() => {
    dismissTimer = null
    visible.value = false
  }, SUCCESS_DISMISS_DELAY_MS)
}

watch(
  () => [props.message, props.level, props.messageId] as const,
  ([message, level]) => {
    clearDismissTimer()
    visible.value = Boolean(message)
    if (message && level === 'success') {
      scheduleSuccessDismiss()
    }
  },
  { immediate: true },
)

onBeforeUnmount(clearDismissTimer)

function handleClose() {
  clearDismissTimer()
  visible.value = false
}
</script>

<template>
  <ElAlert
    v-if="message && visible"
    class="app-notification"
    :type="level"
    :title="message"
    :closable="level === 'error'"
    show-icon
    :role="level === 'error' ? 'alert' : 'status'"
    :aria-live="level === 'error' ? 'assertive' : 'polite'"
    @mouseenter="clearDismissTimer"
    @mouseleave="scheduleSuccessDismiss"
    @focusin="clearDismissTimer"
    @focusout="scheduleSuccessDismiss"
    @close="handleClose"
  />
</template>

<style scoped>
.app-notification {
  margin: 0;
  border-radius: var(--radius-md);
}
</style>
