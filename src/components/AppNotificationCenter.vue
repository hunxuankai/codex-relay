<script setup lang="ts">
import { ElAlert } from 'element-plus'
import { computed, onBeforeUnmount, watch } from 'vue'
import {
  SUCCESS_DISMISS_DELAY_MS,
  useNotificationCenter,
  type NotificationCenter,
  type NotificationEntry,
} from '../composables/useNotificationCenter'

const props = withDefaults(defineProps<{
  hasStatusBar?: boolean
  center?: NotificationCenter | null
}>(), {
  hasStatusBar: true,
  center: null,
})

const injectedCenter = useNotificationCenter()
const activeCenter = computed(() => props.center ?? injectedCenter)
const items = computed<readonly NotificationEntry[]>(() => activeCenter.value?.items.value ?? [])

const timers = new Map<string, ReturnType<typeof setTimeout>>()
const lastRevisions = new Map<string, number>()
const hoveredIds = new Set<string>()
const focusedIds = new Set<string>()

function isPaused(id: string) {
  return hoveredIds.has(id) || focusedIds.has(id)
}

function clearTimer(id: string) {
  const timer = timers.get(id)
  if (timer !== undefined) {
    clearTimeout(timer)
    timers.delete(id)
  }
}

function scheduleDismiss(item: NotificationEntry) {
  clearTimer(item.id)
  if (item.level !== 'success' || isPaused(item.id)) return
  const timer = setTimeout(() => {
    timers.delete(item.id)
    activeCenter.value?.dismiss(item.id)
  }, SUCCESS_DISMISS_DELAY_MS)
  timers.set(item.id, timer)
}

function clearAllTimers() {
  for (const timer of timers.values()) {
    clearTimeout(timer)
  }
  timers.clear()
  lastRevisions.clear()
  hoveredIds.clear()
  focusedIds.clear()
}

watch(
  items,
  (currentItems) => {
    const activeIds = new Set(currentItems.map((item) => item.id))

    for (const id of Array.from(timers.keys())) {
      if (!activeIds.has(id)) {
        clearTimer(id)
      }
    }
    for (const id of Array.from(lastRevisions.keys())) {
      if (!activeIds.has(id)) {
        lastRevisions.delete(id)
        hoveredIds.delete(id)
        focusedIds.delete(id)
      }
    }

    for (const item of currentItems) {
      if (item.level !== 'success') {
        clearTimer(item.id)
        lastRevisions.set(item.id, item.revision)
        continue
      }

      const previousRevision = lastRevisions.get(item.id)
      if (previousRevision !== item.revision) {
        lastRevisions.set(item.id, item.revision)
        scheduleDismiss(item)
      }
    }
  },
  { immediate: true },
)

onBeforeUnmount(clearAllTimers)

function handleMouseEnter(item: NotificationEntry) {
  hoveredIds.add(item.id)
  clearTimer(item.id)
}

function handleMouseLeave(item: NotificationEntry) {
  hoveredIds.delete(item.id)
  scheduleDismiss(item)
}

function handleFocusIn(item: NotificationEntry) {
  focusedIds.add(item.id)
  clearTimer(item.id)
}

function handleFocusOut(item: NotificationEntry, event: FocusEvent) {
  const container = event.currentTarget as HTMLElement | null
  const related = event.relatedTarget as Node | null
  if (container && related && container.contains(related)) {
    return
  }
  focusedIds.delete(item.id)
  scheduleDismiss(item)
}

function handleDismiss(id: string) {
  clearTimer(id)
  hoveredIds.delete(id)
  focusedIds.delete(id)
  lastRevisions.delete(id)
  activeCenter.value?.dismiss(id)
}
</script>

<template>
  <aside
    class="app-notification-center"
    :class="{ 'app-notification-center--with-status-bar': hasStatusBar }"
    aria-label="操作反馈通知"
  >
    <div
      v-for="item in items"
      :key="item.id"
      class="notification-card"
      :class="`notification-card--${item.level}`"
      :role="item.level === 'error' ? 'alert' : 'status'"
      :aria-live="item.level === 'error' ? 'assertive' : 'polite'"
      @mouseenter="handleMouseEnter(item)"
      @mouseleave="handleMouseLeave(item)"
      @focusin="handleFocusIn(item)"
      @focusout="handleFocusOut(item, $event)"
    >
      <ElAlert
        class="notification-alert"
        :type="item.level"
        :title="item.message"
        :closable="false"
        show-icon
        role="none"
      />
      <button
        type="button"
        class="notification-close"
        aria-label="关闭通知"
        title="关闭通知"
        @click="handleDismiss(item.id)"
      >
        <svg
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M18 6 6 18M6 6l12 12" />
        </svg>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.app-notification-center {
  position: fixed;
  right: 1rem;
  bottom: 1rem;
  z-index: 2900;
  width: min(24rem, calc(100vw - 2rem));
  display: flex;
  flex-direction: column-reverse;
  gap: 0.55rem;
  pointer-events: none;
}

.app-notification-center--with-status-bar {
  bottom: 3.1rem;
}

.notification-card {
  position: relative;
  pointer-events: auto;
  border-radius: var(--radius-md);
  background: var(--surface-elevated);
  border: 1px solid var(--border);
  box-shadow: var(--shadow);
  overflow: hidden;
  animation: notification-enter 0.16s var(--ease-standard);
}

.notification-card--success {
  border-color: var(--success-border);
}

.notification-card--error {
  border-color: var(--danger-border);
}

.notification-alert {
  margin: 0;
  border-radius: 0;
  padding-right: 2.6rem;
}

.notification-alert :deep(.el-alert__title) {
  font-size: 0.875rem;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.notification-close {
  position: absolute;
  top: 0.35rem;
  right: 0.35rem;
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  cursor: pointer;
  transition: background-color var(--transition-fast), color var(--transition-fast);
}

.notification-close:hover {
  background: color-mix(in srgb, var(--text-primary) 10%, transparent);
  color: var(--text-primary);
}

@keyframes notification-enter {
  from {
    opacity: 0;
    transform: translateY(8px);
  }

  to {
    opacity: 1;
    transform: translateY(0);
  }
}

@media (max-width: 640px) {
  .app-notification-center,
  .app-notification-center--with-status-bar {
    left: 0.75rem;
    right: 0.75rem;
    bottom: 0.75rem;
    width: auto;
  }
}

@media (prefers-reduced-motion: reduce) {
  .notification-card {
    animation: none;
  }
}
</style>
