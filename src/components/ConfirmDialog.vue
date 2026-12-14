<script setup lang="ts">
import { nextTick, onBeforeUnmount, shallowRef, useId, useTemplateRef, watch } from 'vue'
import { ElButton, ElDialog } from 'element-plus'
import type { ButtonInstance } from 'element-plus'
import AppNotification from './AppNotification.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    message: string
    confirmLabel?: string
    tone?: 'danger' | 'neutral'
    busy?: boolean
    errorMessage?: string | null
  }>(),
  { confirmLabel: '确认', tone: 'danger', busy: false, errorMessage: null },
)

const emit = defineEmits<{
  confirm: []
  cancel: []
}>()

const messageId = useId()
const cancelButton = useTemplateRef<ButtonInstance>('cancelButton')
const previousFocus = shallowRef<HTMLElement | null>(null)
let focusTimer: ReturnType<typeof setTimeout> | null = null
let unmounted = false

function clearFocusTimer() {
  if (focusTimer !== null) {
    clearTimeout(focusTimer)
    focusTimer = null
  }
}

function focusCancelButton() {
  if (unmounted) return
  const element = cancelButton.value?.$el
  if (element instanceof HTMLButtonElement && !element.disabled) {
    element.focus()
  }
}

function scheduleCancelFocus() {
  clearFocusTimer()
  focusTimer = setTimeout(() => {
    focusTimer = null
    focusCancelButton()
  }, 0)
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      await nextTick()
      if (!unmounted) scheduleCancelFocus()
      return
    }
    clearFocusTimer()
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
  clearFocusTimer()
  previousFocus.value = null
})

function handleModelValue(value: boolean) {
  if (!value && props.open && !props.busy) emit('cancel')
}
</script>

<template>
  <ElDialog
    class="confirm-dialog"
    :model-value="open"
    :title="title"
    width="min(28rem, calc(100vw - 2rem))"
    :show-close="false"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    destroy-on-close
    role="alertdialog"
    :aria-describedby="messageId"
    @update:model-value="handleModelValue"
    @open-auto-focus="scheduleCancelFocus"
    @opened="scheduleCancelFocus"
  >
    <p :id="messageId" class="dialog-message">{{ message }}</p>
    <AppNotification class="dialog-error" :message="errorMessage" level="error" inline />
    <template #footer>
      <div class="dialog-actions">
        <ElButton
          ref="cancelButton"
          native-type="button"
          aria-label="取消确认"
          :disabled="busy"
          @click="emit('cancel')"
        >
          取消
        </ElButton>
        <ElButton
          :class="props.tone === 'danger' ? 'danger-button' : 'primary-button'"
          :type="props.tone === 'danger' ? 'danger' : 'primary'"
          native-type="button"
          aria-label="确认操作"
          :loading="busy"
          :disabled="busy"
          @click="emit('confirm')"
        >
          {{ confirmLabel }}
        </ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
.dialog-message {
  margin: 0;
  color: var(--text-primary);
  font-size: 0.92rem;
  line-height: 1.65;
}

.dialog-error {
  margin-top: 0.75rem;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.6rem;
}
</style>
