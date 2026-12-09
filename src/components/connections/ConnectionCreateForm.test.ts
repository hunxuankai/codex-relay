import { flushPromises, mount } from '@vue/test-utils'
import { ElDialog } from 'element-plus'
import { afterEach, describe, expect, it, vi } from 'vitest'
import ConnectionCreateForm from './ConnectionCreateForm.vue'

const draftKey = 'test-key-create-busy-not-real'

afterEach(() => {
  vi.useRealTimers()
})

describe('ConnectionCreateForm', () => {
  it('以弹窗形式渲染，关闭时不渲染表单且打开后支持 busy 防重与失败保留输入', async () => {
    const wrapper = mount(ConnectionCreateForm, {
      props: { open: false, busy: false },
      global: { stubs: { teleport: true } },
    })
    try {
      expect(wrapper.findComponent(ElDialog).exists()).toBe(true)
      expect(wrapper.find('form').exists()).toBe(false)

      await wrapper.setProps({ open: true })
      await flushPromises()
      expect(wrapper.find('form').exists()).toBe(true)

      await wrapper.get('[name="connection-name"]').setValue('新档案')
      await wrapper.get('[name="connection-url"]').setValue('https://connection.example.test/v1')
      await wrapper.get('[name="connection-key"]').setValue(draftKey)
      await wrapper.setProps({ busy: true })
      await wrapper.get('form').trigger('submit')
      expect(wrapper.emitted('create')).toBeUndefined()

      await wrapper.setProps({ busy: false })
      await wrapper.findAll('button').find(button => button.text().trim() === '创建档案')!.trigger('click')
      expect(wrapper.emitted('create')).toHaveLength(1)
      const input = wrapper.emitted('create')![0]![0] as { apiKey: string }
      expect(input.apiKey === draftKey).toBe(true)
    } finally {
      wrapper.unmount()
    }
  })

  it('在弹窗内展示错误并提供刷新基线动作，busy 时阻止关闭且关闭后恢复焦点', async () => {
    vi.useFakeTimers()
    const opener = document.createElement('button')
    opener.textContent = '触发按钮'
    document.body.appendChild(opener)
    opener.focus()

    const wrapper = mount(ConnectionCreateForm, {
      attachTo: document.body,
      props: { open: false, busy: false, errorMessage: null },
      global: { stubs: { teleport: true } },
    })
    try {
      await wrapper.setProps({ open: true })
      await flushPromises()
      vi.runAllTimers()

      await wrapper.setProps({ errorMessage: '关联配置或凭据已变化，请刷新后核对再保存。' })
      expect(wrapper.get('[role="alert"]').text()).toContain('关联配置或凭据已变化')
      await wrapper.get('[aria-label="刷新档案基线"]').trigger('click')
      expect(wrapper.emitted('refresh')).toHaveLength(1)

      await wrapper.setProps({ busy: true })
      wrapper.getComponent(ElDialog).vm.$emit('update:modelValue', false)
      await flushPromises()
      expect(wrapper.emitted('cancel')).toBeUndefined()

      await wrapper.setProps({ busy: false })
      wrapper.getComponent(ElDialog).vm.$emit('update:modelValue', false)
      await flushPromises()
      expect(wrapper.emitted('cancel')).toHaveLength(1)

      await wrapper.setProps({ open: false })
      await flushPromises()
      expect(document.activeElement).toBe(opener)
    } finally {
      wrapper.unmount()
      opener.remove()
    }
  })

  it('打开后立即卸载时安全清理延迟聚焦定时器', async () => {
    vi.useFakeTimers()
    const wrapper = mount(ConnectionCreateForm, {
      props: { open: true, busy: false },
      global: { stubs: { teleport: true } },
    })
    await flushPromises()
    wrapper.unmount()
    expect(() => vi.runAllTimers()).not.toThrow()
  })
})
