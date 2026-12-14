import { inject, provide, readonly, shallowRef, type InjectionKey, type Ref } from 'vue'

export type NotificationLevel = 'success' | 'error'

export interface NotificationEntry {
  id: string
  sourceKey: string
  level: NotificationLevel
  message: string
  messageId: number
  revision: number
}

export interface NotificationSourcePayload {
  level: NotificationLevel
  message: string | null
  messageId: number
}

export interface NotificationCenter {
  items: Readonly<Ref<readonly NotificationEntry[]>>
  syncSource: (sourceKey: string, payload: NotificationSourcePayload) => void
  releaseSource: (sourceKey: string) => void
  dismiss: (id: string) => void
  clear: () => void
}

export const MAX_VISIBLE_NOTIFICATIONS = 4
export const SUCCESS_DISMISS_DELAY_MS = 5_000
export const NOTIFICATION_CENTER_KEY: InjectionKey<NotificationCenter> = Symbol(
  'codex-relay-notification-center',
)

let entrySeed = 0
let sourceSeed = 0

export function createNotificationSourceKey(prefix = 'app-notification'): string {
  return `${prefix}-${++sourceSeed}`
}

function evictIfNeeded(nextItems: NotificationEntry[]): NotificationEntry[] {
  if (nextItems.length <= MAX_VISIBLE_NOTIFICATIONS) return nextItems
  const trimmed = [...nextItems]
  while (trimmed.length > MAX_VISIBLE_NOTIFICATIONS) {
    const oldestSuccessIndex = trimmed.findIndex((item) => item.level === 'success')
    if (oldestSuccessIndex !== -1) {
      trimmed.splice(oldestSuccessIndex, 1)
    } else {
      trimmed.shift()
    }
  }
  return trimmed
}

export function createNotificationCenter(): NotificationCenter {
  const items = shallowRef<NotificationEntry[]>([])

  function syncSource(sourceKey: string, payload: NotificationSourcePayload) {
    const normalizedMessage = payload.message?.trim() ? payload.message : null
    const current = items.value
    const existingIndex = current.findIndex((item) => item.sourceKey === sourceKey)

    if (!normalizedMessage) {
      if (existingIndex === -1) return
      items.value = current.filter((item) => item.sourceKey !== sourceKey)
      return
    }

    const existing = existingIndex !== -1 ? current[existingIndex] : null
    if (
      existing &&
      existing.message === normalizedMessage &&
      existing.level === payload.level &&
      existing.messageId === payload.messageId
    ) {
      return
    }

    const withoutExisting =
      existingIndex !== -1
        ? current.filter((item) => item.sourceKey !== sourceKey)
        : current

    const nextEntry: NotificationEntry = {
      id: existing?.id ?? `notification-${++entrySeed}`,
      sourceKey,
      level: payload.level,
      message: normalizedMessage,
      messageId: payload.messageId,
      revision: existing ? existing.revision + 1 : 1,
    }

    items.value = evictIfNeeded([...withoutExisting, nextEntry])
  }

  function releaseSource(sourceKey: string) {
    const current = items.value
    const next = current.filter(
      (item) => !(item.sourceKey === sourceKey && item.level === 'error'),
    )
    if (next.length !== current.length) {
      items.value = next
    }
  }

  function dismiss(id: string) {
    const current = items.value
    const next = current.filter((item) => item.id !== id)
    if (next.length !== current.length) {
      items.value = next
    }
  }

  function clear() {
    if (items.value.length > 0) {
      items.value = []
    }
  }

  return {
    items: readonly(items),
    syncSource,
    releaseSource,
    dismiss,
    clear,
  }
}

export function provideNotificationCenter(): NotificationCenter {
  const center = createNotificationCenter()
  provide(NOTIFICATION_CENTER_KEY, center)
  return center
}

export function useNotificationCenter(): NotificationCenter | null {
  return inject(NOTIFICATION_CENTER_KEY, null)
}
