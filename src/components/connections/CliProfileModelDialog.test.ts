import { flushPromises, mount } from '@vue/test-utils'
import { expect, it } from 'vitest'
import CliProfileModelDialog from './CliProfileModelDialog.vue'

it('允许将获取的候选另存为手动项，切换绑定时清除旧命令', async () => {
  const wrapper = mount(CliProfileModelDialog, {
    attachTo: document.body,
    props: {
      open: true, profileName: '-desk', candidateScope: 'binding-one', command: 'codex --profile=-desk',
      currentModel: null, modelSource: 'unavailable', linked: true, networkProxyEnabled: true, busy: false,
      candidates: [{ id: 'vendor/model:stable', manual: false, fetched: true }],
    },
  })
  await flushPromises()
  expect(wrapper.text()).toContain('无法安全显示')
  await wrapper.get('[aria-label="手动模型 ID"]').setValue('vendor/model:stable')
  await wrapper.get('form').trigger('submit')
  expect(wrapper.emitted('add')).toEqual([['vendor/model:stable']])
  await wrapper.get('[aria-label="选择模型 vendor/model:stable"]').trigger('click')
  const copy = wrapper.get<HTMLButtonElement>('[aria-label="复制带模型的启动命令"]')
  await copy.trigger('click')
  expect(wrapper.emitted('copy')).toEqual([['codex --profile=-desk -m vendor/model:stable']])
  expect(copy.text()).toContain('已复制')
  await wrapper.setProps({ candidateScope: 'binding-two', candidates: [] })
  expect(copy.element.disabled).toBe(true)
  expect(wrapper.text()).not.toContain(' -m vendor/model:stable')
  wrapper.unmount()
})
