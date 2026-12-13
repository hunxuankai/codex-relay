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

it('支持对候选模型一键触发应用到配置，并在应用成为默认模型后清除旧命令预览', async () => {
  const wrapper = mount(CliProfileModelDialog, {
    attachTo: document.body,
    props: {
      open: true,
      profileName: 'agentrouter',
      candidateScope: 'binding-one',
      command: 'codex -p agentrouter',
      currentModel: 'old-model',
      modelSource: 'default',
      linked: true,
      networkProxyEnabled: false,
      busy: false,
      candidates: [
        { id: 'gpt-6.2-astra', manual: false, fetched: true },
        { id: 'manual-model', manual: true, fetched: false },
      ],
    },
  })
  await flushPromises()
  await wrapper.get('[aria-label="选择模型 gpt-6.2-astra"]').trigger('click')
  expect(wrapper.text()).toContain('codex -p agentrouter -m gpt-6.2-astra')

  await wrapper.get('[aria-label="将模型 gpt-6.2-astra 应用到 agentrouter 配置"]').trigger('click')
  expect(wrapper.emitted('apply')).toEqual([['gpt-6.2-astra']])

  await wrapper.setProps({
    currentModel: 'gpt-6.2-astra',
    modelSource: 'profile',
    candidates: [{ id: 'manual-model', manual: true, fetched: false }],
    successMessage: '已将默认模型「gpt-6.2-astra」应用到 Profile「agentrouter」。',
  })
  expect(wrapper.text()).toContain('gpt-6.2-astra')
  expect(wrapper.text()).toContain('已将默认模型「gpt-6.2-astra」应用到 Profile「agentrouter」。')
  expect(wrapper.get<HTMLButtonElement>('[aria-label="复制带模型的启动命令"]').element.disabled).toBe(true)
  wrapper.unmount()
})

it('在当前模型后括号显示当前等级，并支持切换等级与恢复继承默认', async () => {
  const wrapper = mount(CliProfileModelDialog, {
    attachTo: document.body,
    props: {
      open: true,
      profileName: 'agentrouter',
      candidateScope: 'binding-one',
      command: 'codex -p agentrouter',
      currentModel: 'gpt-6.3-astra',
      modelSource: 'profile',
      currentReasoningEffort: 'high',
      reasoningEffortSource: 'profile',
      reasoningEffortOptions: ['low', 'medium', 'high', 'xhigh', 'max'],
      linked: true,
      networkProxyEnabled: false,
      busy: false,
      candidates: [],
    },
  })
  await flushPromises()
  expect(wrapper.text()).toContain('gpt-6.3-astra (high)')

  const xhighLabel = wrapper.findAll('label').find((item) => item.text().trim() === 'xhigh')!
  await xhighLabel.get('input[type="radio"]').trigger('change')
  await flushPromises()
  expect(wrapper.emitted('applyEffort')).toEqual([['xhigh']])

  await wrapper.get('[aria-label="清除 agentrouter 的独立等级并继承默认"]').trigger('click')
  expect(wrapper.emitted('applyEffort')).toEqual([['xhigh'], [null]])
  wrapper.unmount()
})
