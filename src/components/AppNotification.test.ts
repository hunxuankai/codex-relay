import { mount } from '@vue/test-utils'
import { ElAlert } from 'element-plus'
import { defineComponent, h, nextTick, ref } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  NOTIFICATION_CENTER_KEY,
  createNotificationCenter,
} from '../composables/useNotificationCenter'
import AppNotification from './AppNotification.vue'
import AppNotificationCenter from './AppNotificationCenter.vue'

afterEach(() => {
  vi.clearAllTimers()
  vi.useRealTimers()
})

describe('AppNotification', () => {
  it('uses an Element Plus alert while preserving live-region semantics in standalone floating mode', () => {
    const success = mount(AppNotification, {
      props: { message: '保存成功。', level: 'success' },
    })
    const error = mount(AppNotification, {
      props: { message: '保存失败。', level: 'error' },
    })

    expect(success.getComponent(ElAlert).props()).toMatchObject({
      type: 'success',
      closable: false,
    })
    expect(success.get('[role="status"]').text()).toContain('保存成功。')
    expect(success.get('button[aria-label="关闭通知"]').attributes('type')).toBe('button')
    expect(error.get('[role="alert"]').text()).toContain('保存失败。')
    expect(error.get('button[aria-label="关闭通知"]').attributes('type')).toBe('button')

    success.unmount()
    error.unmount()
  })

  it('automatically dismisses success feedback after five seconds while keeping errors visible', async () => {
    vi.useFakeTimers()
    const success = mount(AppNotification, {
      props: { message: '保存成功。', level: 'success' },
    })
    const error = mount(AppNotification, {
      props: { message: '保存失败。', level: 'error' },
    })

    await vi.advanceTimersByTimeAsync(5_000)
    await nextTick()

    expect(success.find('[role="status"]').exists()).toBe(false)
    expect(error.find('[role="alert"]').exists()).toBe(true)

    success.unmount()
    error.unmount()
  })

  it('restarts the dismiss timer for a new notification identifier', async () => {
    vi.useFakeTimers()
    const wrapper = mount(AppNotification, {
      props: { message: '保存成功。', level: 'success', messageId: 0 },
    })

    await vi.advanceTimersByTimeAsync(4_000)
    await wrapper.setProps({ messageId: 1 })
    await vi.advanceTimersByTimeAsync(1_000)
    await nextTick()

    expect(wrapper.find('[role="status"]').exists()).toBe(true)

    await vi.advanceTimersByTimeAsync(4_000)
    await nextTick()

    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    wrapper.unmount()
  })

  it('delegates to the injected notification center without in-flow DOM and keeps success notices across view switches', async () => {
    vi.useFakeTimers()
    const center = createNotificationCenter()
    const showView = ref(true)

    const Host = defineComponent({
      setup() {
        return () =>
          h('div', [
            h(
              'div',
              { class: 'in-flow-view' },
              showView.value
                ? [
                    h(AppNotification, { message: '已切换 Provider。', level: 'success' }),
                    h(AppNotification, { message: '读取失败。', level: 'error' }),
                  ]
                : [],
            ),
            h(AppNotificationCenter),
          ])
      },
    })

    const wrapper = mount(Host, {
      global: {
        provide: {
          [NOTIFICATION_CENTER_KEY as symbol]: center,
        },
      },
    })

    // No in-flow elements are rendered inside the view container.
    expect(wrapper.get('.in-flow-view').element.children).toHaveLength(0)

    const floating = wrapper.get('[aria-label="操作反馈通知"]')
    expect(floating.get('[role="status"]').text()).toContain('已切换 Provider。')
    expect(floating.get('[role="alert"]').text()).toContain('读取失败。')

    // Switching away clears the stale view error but keeps the transient success toast.
    showView.value = false
    await nextTick()

    expect(floating.find('[role="alert"]').exists()).toBe(false)
    expect(floating.find('[role="status"]').exists()).toBe(true)

    await vi.advanceTimersByTimeAsync(5_000)
    await nextTick()
    expect(floating.find('[role="status"]').exists()).toBe(false)

    wrapper.unmount()
  })

  it('renders in-flow alert when inline mode is explicitly requested', async () => {
    const center = createNotificationCenter()
    const wrapper = mount(AppNotification, {
      props: { message: '确认操作失败。', level: 'error', inline: true },
      global: {
        provide: {
          [NOTIFICATION_CENTER_KEY as symbol]: center,
        },
      },
    })

    expect(center.items.value).toHaveLength(0)
    expect(wrapper.get('[role="alert"]').text()).toContain('确认操作失败。')
    expect(wrapper.getComponent(ElAlert).props('closable')).toBe(true)

    wrapper.unmount()
  })
})
