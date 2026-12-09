import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import ConnectionCreateForm from './ConnectionCreateForm.vue'

const draftKey = 'test-key-create-busy-not-real'

describe('ConnectionCreateForm', () => {
  it('busy 时拒绝表单提交，恢复可编辑后保留原输入', async () => {
    const wrapper = mount(ConnectionCreateForm, { props: { busy: false } })
    try {
      await wrapper.get('[name="connection-name"]').setValue('新档案')
      await wrapper.get('[name="connection-url"]').setValue('https://connection.example.test/v1')
      await wrapper.get('[name="connection-key"]').setValue(draftKey)
      await wrapper.setProps({ busy: true })
      await wrapper.get('form').trigger('submit')
      expect(wrapper.emitted('create')).toBeUndefined()
      await wrapper.setProps({ busy: false })
      await wrapper.get('form').trigger('submit')
      expect(wrapper.emitted('create')).toHaveLength(1)
      const input = wrapper.emitted('create')![0]![0] as { apiKey: string }
      expect(input.apiKey === draftKey).toBe(true)
    } finally {
      wrapper.unmount()
    }
  })
})
