import { defineComponent, h, isReadonly } from 'vue'
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import {
  MAX_VISIBLE_NOTIFICATIONS,
  createNotificationCenter,
  provideNotificationCenter,
  useNotificationCenter,
} from './useNotificationCenter'

describe('useNotificationCenter', () => {
  it('exposes readonly items and supports provide/inject across components', () => {
    let injected: ReturnType<typeof useNotificationCenter> = null
    const Child = defineComponent({
      setup() {
        injected = useNotificationCenter()
        return () => h('div')
      },
    })
    const Parent = defineComponent({
      setup() {
        provideNotificationCenter()
        return () => h(Child)
      },
    })

    const wrapper = mount(Parent)
    expect(injected).not.toBeNull()
    expect(isReadonly(injected!.items)).toBe(true)
    wrapper.unmount()
  })

  it('upserts by sourceKey, bumps revision on new messageId, and promotes updated item', () => {
    const center = createNotificationCenter()

    center.syncSource('provider-success', {
      level: 'success',
      message: '保存成功。',
      messageId: 1,
    })
    center.syncSource('settings-success', {
      level: 'success',
      message: '设置已更新。',
      messageId: 1,
    })

    expect(center.items.value.map((item) => item.sourceKey)).toEqual([
      'provider-success',
      'settings-success',
    ])

    const firstRevision = center.items.value[0]!.revision
    center.syncSource('provider-success', {
      level: 'success',
      message: '保存成功。',
      messageId: 2,
    })

    expect(center.items.value).toHaveLength(2)
    expect(center.items.value.map((item) => item.sourceKey)).toEqual([
      'settings-success',
      'provider-success',
    ])
    expect(center.items.value[1]!.revision).toBeGreaterThan(firstRevision)
  })

  it('removes source entries when message becomes empty, while releaseSource keeps transient success notices', () => {
    const center = createNotificationCenter()

    center.syncSource('view-success', { level: 'success', message: '操作已完成。', messageId: 1 })
    center.syncSource('view-error', { level: 'error', message: '操作失败。', messageId: 1 })

    // Unmounting a view keeps success toast visible so switching tabs does not cut it off,
    // while clearing stale view-scoped errors.
    center.releaseSource('view-success')
    center.releaseSource('view-error')

    expect(center.items.value).toHaveLength(1)
    expect(center.items.value[0]).toMatchObject({
      level: 'success',
      message: '操作已完成。',
    })

    // Explicitly clearing an active source removes it immediately.
    center.syncSource('active-error', { level: 'error', message: '写入冲突。', messageId: 1 })
    center.syncSource('active-error', { level: 'error', message: null, messageId: 1 })
    expect(center.items.value.some((item) => item.sourceKey === 'active-error')).toBe(false)
  })

  it('caps visible items at MAX_VISIBLE_NOTIFICATIONS and evicts oldest success before errors', () => {
    const center = createNotificationCenter()

    center.syncSource('e1', { level: 'error', message: '错误 1', messageId: 1 })
    center.syncSource('s1', { level: 'success', message: '成功 1', messageId: 1 })
    center.syncSource('e2', { level: 'error', message: '错误 2', messageId: 1 })
    center.syncSource('s2', { level: 'success', message: '成功 2', messageId: 1 })
    center.syncSource('s3', { level: 'success', message: '成功 3', messageId: 1 })

    expect(center.items.value).toHaveLength(MAX_VISIBLE_NOTIFICATIONS)
    expect(center.items.value.map((item) => item.message)).toEqual([
      '错误 1',
      '错误 2',
      '成功 2',
      '成功 3',
    ])

    // When all remaining items are errors, evict the oldest error.
    center.clear()
    for (let index = 1; index <= MAX_VISIBLE_NOTIFICATIONS + 1; index += 1) {
      center.syncSource(`err-${index}`, { level: 'error', message: `错误 ${index}`, messageId: 1 })
    }
    expect(center.items.value).toHaveLength(MAX_VISIBLE_NOTIFICATIONS)
    expect(center.items.value.map((item) => item.message)).toEqual([
      '错误 2',
      '错误 3',
      '错误 4',
      '错误 5',
    ])
  })

  it('supports dismissing a specific item and clearing all items', () => {
    const center = createNotificationCenter()
    center.syncSource('a', { level: 'success', message: '第一条', messageId: 1 })
    center.syncSource('b', { level: 'error', message: '第二条', messageId: 1 })

    const firstId = center.items.value[0]!.id
    center.dismiss(firstId)
    expect(center.items.value.map((item) => item.message)).toEqual(['第二条'])

    center.clear()
    expect(center.items.value).toEqual([])
  })
})
