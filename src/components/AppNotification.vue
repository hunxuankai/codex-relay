<script setup lang="ts">
import { ElAlert } from 'element-plus'
import { computed, onBeforeUnmount, shallowRef, watch } from 'vue'
import {
  SUCCESS_DISMISS_DELAY_MS,
  createNotificationCenter,
  createNotificationSourceKey,
  useNotificationCenter,
} from '../composables/useNotificationCenter'
import AppNotificationCenter from './AppNotificationCenter.vue'

const props = withDefaults(defineProps<{
  message: string | null
  level: 'success' | 'error'
  messageId?: number
  inline?: boolean
}>(), {
  messageId: 0,
  inline: false,
})

const sourceKey = createNotificationSourceKey()
const injectedCenter = useNotificationCenter()
const fallbackCenter = injectedCenter ? null : createNotificationCenter()
const activeCenter = computed(() => (props.inline ? null : (injectedCenter ?? fallbackCenter)))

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
  if (!props.inline || !props.message || props.level !== 'success') return
  dismissTimer = setTimeout(() => {
    dismissTimer = null
    visible.value = false
  }, SUCCESS_DISMISS_DELAY_MS)
}

watch(
  () => [props.message, props.level, props.messageId, props.inline] as const,
  ([message, level, messageId, inline]) => {
    clearDismissTimer()
    if (inline) {
      ;(injectedCenter ?? fallbackCenter)?.syncSource(sourceKey, {
        level,
        message: null,
        messageId,
      })
      visible.value = Boolean(message)
      if (message && level === 'success') {
        scheduleSuccessDismiss()
      }
      return
    }

    visible.value = false
    activeCenter.value?.syncSource(sourceKey, {
      level,
      message,
      messageId,
    })
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  clearDismissTimer()
  ;(injectedCenter ?? fallbackCenter)?.releaseSource(sourceKey)
})

function handleClose() {
  clearDismissTimer()
  visible.value = false
}
</script>

<template>
  <ElAlert
    v-if="inline && message && visible"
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
  <AppNotificationCenter
    v-else-if="fallbackCenter && fallbackCenter.items.value.length > 0"
    :center="fallbackCenter"
    :has-status-bar="false"
  />
</template>

<style scoped>
.app-notification {
  margin: 0;
  border-radius: var(--radius-md);
}
</style>
