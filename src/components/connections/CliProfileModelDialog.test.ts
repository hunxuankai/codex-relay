import { flushPromises, mount } from '@vue/test-utils'
import { expect, it } from 'vitest'
import CliProfileModelDialog from './CliProfileModelDialog.vue'

it('允许添加继承的同名模型，仍校验格式并拦截已保存的手动项和独立模型', async () => {
  const model = 'gpt-6.3-astra'
  const wrapper = mount(CliProfileModelDialog, {
    attachTo: document.body,
    props: {
      open: true, profileName: 'desk', candidateScope: 'profile:desk', command: 'codex -p desk',
      currentModel: model, modelSource: 'default',
      currentReasoningEffort: 'max', reasoningEffortSource: 'default',
      reasoningEffortOptions: ['low', 'medium', 'high', 'xhigh', 'max'],
      candidates: [],
      linked: false, networkProxyEnabled: false, busy: false,
    },
  })
  await flushPromises()
  expect(wrapper.get('.default-model-row').text()).toContain('继承默认配置')
  expect(wrapper.text()).toContain('等级继承默认配置')
  const input = wrapper.get('[aria-label="手动模型 ID"]')
  const add = wrapper.findAll('button').find((button) => button.text() === '添加模型')!
  await input.setValue('bad model')
  await wrapper.get('form').trigger('submit')
  expect(wrapper.get('[role="alert"]').text()).toContain('模型 ID 格式无效')

  await input.setValue(` ${model} `)
  await add.trigger('click')
  expect(wrapper.emitted('add')).toEqual([[model]])
  expect(wrapper.emitted('apply')).toBeUndefined()
  expect(wrapper.get('.default-model-row').text()).toContain('继承默认配置')
  expect(wrapper.text()).toContain('等级继承默认配置')

  await wrapper.setProps({ candidates: [{ id: model, manual: true, fetched: false }] })
  await input.setValue(model)
  await wrapper.get('form').trigger('submit')
  expect(wrapper.get('[role="alert"]').text()).toContain('该模型已是手动候选')

  await wrapper.setProps({ modelSource: 'profile', candidates: [] })
  await wrapper.get('form').trigger('submit')
  expect(wrapper.get('[role="alert"]').text()).toContain('该模型已是当前默认模型')
  expect(wrapper.emitted('add')).toEqual([[model]])
  wrapper.unmount()
})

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

it.each(['old-model', 'gpt-6.2-astra'])('从继承 %s 改为独立模型时清除对应的选择和复制反馈', async (currentModel) => {
  const candidates = [
    { id: 'gpt-6.2-astra', manual: false, fetched: true },
    { id: 'manual-model', manual: true, fetched: false },
  ]
  const wrapper = mount(CliProfileModelDialog, {
    attachTo: document.body,
    props: {
      open: true,
      profileName: 'agentrouter',
      candidateScope: 'binding-one',
      command: 'codex -p agentrouter',
      currentModel,
      modelSource: 'default',
      linked: true,
      networkProxyEnabled: false,
      busy: false,
      candidates,
    },
  })
  await flushPromises()
  await wrapper.get('[aria-label="选择模型 gpt-6.2-astra"]').trigger('click')
  expect(wrapper.text()).toContain('codex -p agentrouter -m gpt-6.2-astra')
  const copy = wrapper.get<HTMLButtonElement>('[aria-label="复制带模型的启动命令"]')
  await copy.trigger('click')
  expect(copy.text()).toContain('已复制')

  await wrapper.get('[aria-label="将模型 gpt-6.2-astra 应用到 agentrouter 配置"]').trigger('click')
  expect(wrapper.emitted('apply')).toEqual([['gpt-6.2-astra']])

  await wrapper.setProps({
    currentModel: 'gpt-6.2-astra',
    modelSource: 'profile',
    candidates: candidates.slice(1),
    successMessage: '已将默认模型「gpt-6.2-astra」应用到 Profile「agentrouter」。',
  })
  expect(wrapper.text()).toContain('gpt-6.2-astra')
  expect(wrapper.text()).toContain('已将默认模型「gpt-6.2-astra」应用到 Profile「agentrouter」。')
  expect(copy.element.disabled).toBe(true)
  expect(copy.text()).toContain('复制命令')

  await wrapper.setProps({ modelSource: 'default', candidates })
  expect(wrapper.get('[aria-label="选择模型 gpt-6.2-astra"]').attributes('aria-pressed')).toBe('false')
  expect(wrapper.text()).not.toContain(' -m gpt-6.2-astra')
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
