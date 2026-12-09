import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { RelayCommandError } from '../services/tauri'
import type { ConnectionList } from '../types/connection'
import ConnectionsView from './ConnectionsView.vue'

const commands = vi.hoisted(() => ({
  listConnectionProfiles: vi.fn(),
  createConnectionProfile: vi.fn(),
  onProvidersChanged: vi.fn(),
}))

vi.mock('../services/tauri', async (importOriginal) => ({
  ...await importOriginal<typeof import('../services/tauri')>(),
  ...commands,
}))

const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
const initial: ConnectionList = {
  profiles: [], globalBindings: {}, cliBindings: {},
  fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
}
const draftKey = 'test-key-create-form-not-real'
const conflictMessage = '关联配置或凭据已变化，请刷新后核对再保存。'

async function clickButton(wrapper: VueWrapper, text: string) {
  const button = wrapper.findAll('button').find(button => button.text() === text)
  expect(button, text).toBeDefined()
  await button!.trigger('click')
}

async function fillDraft(wrapper: VueWrapper) {
  await clickButton(wrapper, '新建档案')
  await wrapper.get('[name="connection-name"]').setValue('独立档案')
  await wrapper.get('[name="connection-url"]').setValue('https://connection.example.test/v1')
  await wrapper.get('[name="connection-key"]').setValue(draftKey)
}

function keyValue(wrapper: VueWrapper) {
  return (wrapper.get('[name="connection-key"]').element as HTMLInputElement).value
}

function mountView() {
  return mount(ConnectionsView, {
    global: { stubs: { ProviderApiKeyManagerDialog: true, ProviderBaseUrlManagerDialog: true, ConfirmDialog: true } },
  })
}

let wrapper: VueWrapper
beforeEach(() => {
  vi.resetAllMocks()
  commands.listConnectionProfiles.mockResolvedValue(initial)
  commands.onProvidersChanged.mockResolvedValue(() => {})
  wrapper = mountView()
})
afterEach(() => wrapper.unmount())

describe('连接档案创建', () => {
  it('失败与刷新保留遮挡输入，用新基线重试成功后清空表单', async () => {
    await flushPromises()
    await fillDraft(wrapper)
    let reject!: (error: Error) => void
    commands.createConnectionProfile.mockReturnValueOnce(new Promise((_resolve, fail) => { reject = fail }))
    await wrapper.get('form').trigger('submit')
    expect(wrapper.get('[name="connection-key"]').attributes('disabled')).toBeDefined()
    await wrapper.get('form').trigger('submit')
    expect(commands.createConnectionProfile).toHaveBeenCalledTimes(1)
    reject(new RelayCommandError('EXTERNAL_MODIFICATION_CONFLICT', conflictMessage))
    await flushPromises()

    expect(wrapper.text()).toContain(conflictMessage)
    expect(keyValue(wrapper) === draftKey).toBe(true)
    expect(wrapper.get('[name="connection-key"]').attributes('type')).toBe('password')
    expect(wrapper.text()).not.toContain('API Key 为必填项')
    expect(wrapper.text()).not.toContain(draftKey)
    commands.onProvidersChanged.mock.calls[0]![0]()
    await flushPromises()
    expect(wrapper.text()).toContain(conflictMessage)
    expect(keyValue(wrapper) === draftKey).toBe(true)

    const refreshed: ConnectionList = {
      ...initial,
      fingerprints: { ...initial.fingerprints, config: { exists: true, len: 2, modifiedUnixMillis: 2, sha256: 'new-config' } },
    }
    commands.listConnectionProfiles.mockResolvedValue(refreshed)
    await clickButton(wrapper, '刷新')
    await flushPromises()
    expect(keyValue(wrapper) === draftKey).toBe(true)
    expect(commands.createConnectionProfile).toHaveBeenCalledTimes(1)

    commands.createConnectionProfile.mockResolvedValue({
      ...refreshed,
      profiles: [{ id: 'created', name: '独立档案', baseUrls: [], apiKeys: [{ id: 'key', name: '主密钥' }], revision: 1 }],
    })
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    const submitted = commands.createConnectionProfile.mock.calls[1]![0]
    expect(submitted.apiKey === draftKey).toBe(true)
    expect(submitted.expectedFiles).toEqual(refreshed.fingerprints)
    expect(wrapper.find('form').exists()).toBe(false)
    expect(wrapper.text()).toContain('已创建连接档案「独立档案」。')
    await clickButton(wrapper, '新建档案')
    expect(keyValue(wrapper)).toBe('')
  })

  it.each(['取消', '收起表单', '离开页面'])('%s 后重新打开表单不保留密钥', async (action) => {
    await flushPromises()
    await fillDraft(wrapper)
    if (action === '离开页面') {
      wrapper.unmount()
      wrapper = mountView()
      await flushPromises()
    } else {
      await clickButton(wrapper, action)
    }
    expect(wrapper.find('form').exists()).toBe(false)
    await clickButton(wrapper, '新建档案')
    expect(keyValue(wrapper)).toBe('')
    expect(commands.createConnectionProfile).not.toHaveBeenCalled()
  })
})
