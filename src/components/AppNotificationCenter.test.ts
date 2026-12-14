import { mount } from '@vue/test-utils'
import { ElAlert } from 'element-plus'
import { nextTick } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createNotificationCenter, NOTIFICATION_CENTER_KEY } from '../composables/useNotificationCenter'
import AppNotificationCenter from './AppNotificationCenter.vue'

afterEach(() => {
  vi.clearAllTimers()
  vi.useRealTimers()
})

function mountCenter(hasStatusBar = true) {
  const center = createNotificationCenter()
  const wrapper = mount(AppNotificationCenter, {
    props: { hasStatusBar },
    global: {
      provide: {
        [NOTIFICATION_CENTER_KEY as symbol]: center,
      },
    },
  })
  return { center, wrapper }
}

describe('AppNotificationCenter', () => {
  it('renders floating notifications with proper live-region semantics and native close buttons', async () => {
    const { center, wrapper } = mountCenter(true)

    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)

    center.syncSource('ok', { level: 'success', message: '配置已保存。', messageId: 1 })
    center.syncSource('err', { level: 'error', message: '写入失败。', messageId: 1 })
    await nextTick()

    expect(wrapper.get('.app-notification-center').classes()).toContain(
      'app-notification-center--with-status-bar',
    )
    expect(wrapper.findAllComponents(ElAlert)).toHaveLength(2)

    const statusCard = wrapper.get('[role="status"]')
    expect(statusCard.attributes('aria-live')).toBe('polite')
    expect(statusCard.text()).toContain('配置已保存。')
    expect(statusCard.get('button[aria-label="关闭通知"]').attributes('type')).toBe('button')

    const alertCard = wrapper.get('[role="alert"]')
    expect(alertCard.attributes('aria-live')).toBe('assertive')
    expect(alertCard.text()).toContain('写入失败。')
    expect(alertCard.get('button[aria-label="关闭通知"]').attributes('type')).toBe('button')

    wrapper.unmount()
  })

  it('auto-dismisses success notices after five seconds, pauses on hover/focus, and keeps errors visible', async () => {
    vi.useFakeTimers()
    const { center, wrapper } = mountCenter(false)

    expect(wrapper.get('.app-notification-center').classes()).not.toContain(
      'app-notification-center--with-status-bar',
    )

    center.syncSource('ok', { level: 'success', message: '已切换。', messageId: 1 })
    center.syncSource('err', { level: 'error', message: '切换失败。', messageId: 1 })
    await nextTick()

    const statusCard = wrapper.get('[role="status"]')
    await vi.advanceTimersByTimeAsync(4_000)
    await statusCard.trigger('mouseenter')
    await vi.advanceTimersByTimeAsync(5_000)
    await nextTick()
    expect(wrapper.find('[role="status"]').exists()).toBe(true)

    await statusCard.trigger('mouseleave')
    await vi.advanceTimersByTimeAsync(4_900)
    await nextTick()
    expect(wrapper.find('[role="status"]').exists()).toBe(true)

    await statusCard.trigger('focusin')
    await vi.advanceTimersByTimeAsync(5_000)
    await nextTick()
    expect(wrapper.find('[role="status"]').exists()).toBe(true)

    await statusCard.trigger('focusout')
    await vi.advanceTimersByTimeAsync(5_000)
    await nextTick()
    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    expect(wrapper.find('[role="alert"]').exists()).toBe(true)

    await wrapper.get('[role="alert"] button[aria-label="关闭通知"]').trigger('click')
    await nextTick()
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)

    wrapper.unmount()
  })

  it('restarts the auto-dismiss timer when a source revision increments and supports manual close on success', async () => {
    vi.useFakeTimers()
    const { center, wrapper } = mountCenter(true)

    center.syncSource('ok', { level: 'success', message: '保存成功。', messageId: 1 })
    await nextTick()

    await vi.advanceTimersByTimeAsync(4_000)
    center.syncSource('ok', { level: 'success', message: '保存成功。', messageId: 2 })
    await nextTick()

    await vi.advanceTimersByTimeAsync(2_000)
    await nextTick()
    expect(wrapper.find('[role="status"]').exists()).toBe(true)

    await wrapper.get('[role="status"] button[aria-label="关闭通知"]').trigger('click')
    await nextTick()
    expect(wrapper.find('[role="status"]').exists()).toBe(false)

    wrapper.unmount()
  })
})
