import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import { ElDialog } from 'element-plus'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import ConnectionCreateForm from '../components/connections/ConnectionCreateForm.vue'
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
  profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [],
  fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
}
const draftKey = 'test-key-create-form-not-real'
const conflictMessage = '关联配置或凭据已变化，请刷新后核对再保存。'

async function clickButton(wrapper: VueWrapper, text: string) {
  const button = wrapper.findAll('button').find(button => button.text().trim() === text)
  expect(button, text).toBeDefined()
  await button!.trigger('click')
}

async function fillDraft(wrapper: VueWrapper) {
  await clickButton(wrapper, '新建档案')
  await flushPromises()
  await wrapper.get('[name="connection-name"]').setValue('独立档案')
  await wrapper.get('[name="connection-url"]').setValue('https://connection.example.test/v1')
  await wrapper.get('[name="connection-key"]').setValue(draftKey)
}

function keyValue(wrapper: VueWrapper) {
  return (wrapper.get('[name="connection-key"]').element as HTMLInputElement).value
}

function mountView() {
  return mount(ConnectionsView, {
    global: {
      stubs: {
        teleport: true,
        ProviderApiKeyManagerDialog: true,
        ProviderBaseUrlManagerDialog: true,
        ConfirmDialog: true,
      },
    },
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
  it('以弹窗展示创建表单，失败与弹窗内刷新保留遮挡输入，重试成功后关闭并清空', async () => {
    await flushPromises()
    expect(wrapper.find('form').exists()).toBe(false)

    await fillDraft(wrapper)
    const createDialog = wrapper.getComponent(ConnectionCreateForm).getComponent(ElDialog)
    expect(createDialog.props('modelValue')).toBe(true)
    expect(wrapper.text()).not.toContain('收起表单')

    let reject!: (error: Error) => void
    commands.createConnectionProfile.mockReturnValueOnce(new Promise((_resolve, fail) => { reject = fail }))
    await wrapper.get('form').trigger('submit')
    expect(wrapper.get('[name="connection-key"]').attributes('disabled')).toBeDefined()
    await wrapper.get('form').trigger('submit')
    expect(commands.createConnectionProfile).toHaveBeenCalledTimes(1)
    reject(new RelayCommandError('EXTERNAL_MODIFICATION_CONFLICT', conflictMessage))
    await flushPromises()

    expect(wrapper.getComponent(ConnectionCreateForm).get('[role="alert"]').text()).toContain(conflictMessage)
    expect(keyValue(wrapper) === draftKey).toBe(true)
    expect(wrapper.get('[name="connection-key"]').attributes('type')).toBe('password')
    expect(wrapper.text()).not.toContain('API Key 为必填项')
    expect(wrapper.text()).not.toContain(draftKey)
    commands.onProvidersChanged.mock.calls[0]![0]()
    await flushPromises()
    expect(wrapper.getComponent(ConnectionCreateForm).get('[role="alert"]').text()).toContain(conflictMessage)
    expect(keyValue(wrapper) === draftKey).toBe(true)

    const refreshed: ConnectionList = {
      ...initial,
      fingerprints: { ...initial.fingerprints, config: { exists: true, len: 2, modifiedUnixMillis: 2, sha256: 'new-config' } },
    }
    commands.listConnectionProfiles.mockResolvedValue(refreshed)
    await wrapper.get('[aria-label="刷新档案基线"]').trigger('click')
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
    await flushPromises()
    expect(keyValue(wrapper)).toBe('')
  })

  it.each(['取消', '关闭弹窗', '离开页面'])('%s 后重新打开弹窗不保留密钥', async (action) => {
    await flushPromises()
    await fillDraft(wrapper)
    if (action === '离开页面') {
      wrapper.unmount()
      wrapper = mountView()
      await flushPromises()
    } else if (action === '关闭弹窗') {
      wrapper.getComponent(ConnectionCreateForm).getComponent(ElDialog).vm.$emit('update:modelValue', false)
      await flushPromises()
    } else {
      await clickButton(wrapper, action)
      await flushPromises()
    }
    expect(wrapper.find('form').exists()).toBe(false)
    await clickButton(wrapper, '新建档案')
    await flushPromises()
    expect(keyValue(wrapper)).toBe('')
    expect(commands.createConnectionProfile).not.toHaveBeenCalled()
  })

  it('档案卡片点击“创建 CLI Profiles”会发出对应连接档案 ID 以便直达创建弹窗', async () => {
    commands.listConnectionProfiles.mockResolvedValue({
      profiles: [{
        id: 'conn-1',
        name: '共享档案',
        revision: 1,
        baseUrls: [{ id: 'u1', name: '主地址', url: 'https://shared.example.test/v1' }],
        apiKeys: [{ id: 'k1', name: '主密钥' }],
      }],
      globalBindings: {},
      cliBindings: {},
      referenceStates: [],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    })
    const wrapper = mount(ConnectionsView, { global: { stubs: { teleport: true } } })
    await flushPromises()
    await wrapper.get('[aria-label="从 共享档案 创建 CLI Profiles"]').trigger('click')
    expect(wrapper.emitted('createCliProfiles')).toEqual([['conn-1']])
    wrapper.unmount()
  })

  it('将缺失与漂移登记显示为需处理，异常可直接打开对应处理入口', async () => {
    commands.listConnectionProfiles.mockResolvedValue({
      ...initial,
      profiles: [{ id: 'qian', name: 'Qian Dao', revision: 1, baseUrls: [{ id: 'u', name: '主地址', url: 'https://q.test/v1' }], apiKeys: [{ id: 'k', name: '主用' }] }],
      globalBindings: { qiandao: { connectionId: 'qian', baseUrlId: 'u', apiKeyId: 'k' } },
      cliBindings: { qiandao: { connectionId: 'qian', baseUrlId: 'u', apiKeyId: 'k', authMode: 'envKey' } },
      referenceStates: [
        { scope: 'global', target: 'qiandao', connectionId: 'qian', targetName: null, status: 'missingTarget', reasons: ['targetMissing'], observation: 'g', actualAuthMode: null },
        { scope: 'cli', target: 'qiandao', connectionId: 'qian', targetName: null, status: 'modified', reasons: ['authModeChanged'], observation: 'p', actualAuthMode: 'bearerToken' },
      ],
    })
    wrapper.unmount()
    wrapper = mount(ConnectionsView, { global: { stubs: { ConnectionReferenceRepairDialog: true, ProviderApiKeyManagerDialog: true, ProviderBaseUrlManagerDialog: true, ConfirmDialog: true } } })
    await flushPromises()
    expect(wrapper.text()).toContain('已登记关联 2 · 需处理 2')
    expect(wrapper.text()).toContain('全局：qiandao · 目标已不存在')
    expect(wrapper.text()).toContain('CLI：qiandao · 配置已变化')
    const trigger = wrapper.get('[aria-label="处理 全局 qiandao 的关联"]')
    await trigger.trigger('click')
    const dialog = wrapper.get('connection-reference-repair-dialog-stub')
    expect(dialog.attributes('reference')).toBeDefined()
    const deleteButton = wrapper.findAll('button').find(item => item.text() === '删除档案')!
    expect(deleteButton.attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('先处理异常关联')
  })

  it('正常引用显示目标名称和 ID，可定位全局与 CLI，待核验仍阻止删除', async () => {
    commands.listConnectionProfiles.mockResolvedValue({
      ...initial,
      profiles: [{ id: 'shared', name: '共享档案', revision: 1, baseUrls: [], apiKeys: [] }],
      globalBindings: { route: { connectionId: 'shared', baseUrlId: 'u', apiKeyId: 'k' } },
      cliBindings: { work: { connectionId: 'shared', baseUrlId: 'u', apiKeyId: 'k' }, unknown: { connectionId: 'shared', baseUrlId: 'u', apiKeyId: 'k' } },
      referenceStates: [
        { scope: 'global', target: 'route', targetName: '全局路由', connectionId: 'shared', status: 'matched', reasons: [], actualAuthMode: null, observation: 'g' },
        { scope: 'cli', target: 'work', targetName: null, connectionId: 'shared', status: 'matched', reasons: [], actualAuthMode: 'bearerToken', observation: 'c' },
      ],
    })
    await wrapper.findAll('button').find(item => item.text() === '刷新')!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('全局：全局路由（route） · 正常关联')
    expect(wrapper.text()).toContain('已登记关联 3 · 需处理 1')
    await wrapper.get('[aria-label="定位 全局 route"]').trigger('click')
    await wrapper.get('[aria-label="定位 CLI work"]').trigger('click')
    expect(wrapper.emitted('locateReference')).toEqual([['global', 'route'], ['cli', 'work']])
    expect(wrapper.findAll('button').find(item => item.text() === '删除档案')!.attributes('disabled')).toBeDefined()
  })

  it('支持按关联状态快速筛选需处理与未被引用的档案，并可恢复全部视图', async () => {
    commands.listConnectionProfiles.mockResolvedValue({
      ...initial,
      profiles: [
        { id: 'conn-ok', name: '正常档案', revision: 1, baseUrls: [{ id: 'u1', name: '主地址', url: 'https://a.test/v1' }], apiKeys: [{ id: 'k1', name: '主用' }] },
        { id: 'conn-warn', name: '异常档案', revision: 1, baseUrls: [{ id: 'u2', name: '主地址', url: 'https://b.test/v1' }], apiKeys: [{ id: 'k2', name: '主用' }] },
        { id: 'conn-free', name: '空闲档案', revision: 1, baseUrls: [{ id: 'u3', name: '主地址', url: 'https://c.test/v1' }], apiKeys: [{ id: 'k3', name: '主用' }] },
      ],
      globalBindings: {
        okTarget: { connectionId: 'conn-ok', baseUrlId: 'u1', apiKeyId: 'k1' },
        missingTarget: { connectionId: 'conn-warn', baseUrlId: 'u2', apiKeyId: 'k2' },
      },
      cliBindings: {},
      referenceStates: [
        { scope: 'global', target: 'okTarget', connectionId: 'conn-ok', targetName: '正常目标', status: 'matched', reasons: [], actualAuthMode: null, observation: 'o1' },
        { scope: 'global', target: 'missingTarget', connectionId: 'conn-warn', targetName: null, status: 'missingTarget', reasons: ['targetMissing'], actualAuthMode: null, observation: 'o2' },
      ],
    })
    await clickButton(wrapper, '刷新')
    await flushPromises()

    expect(wrapper.findAll('.connection-card')).toHaveLength(3)

    await wrapper.get('[aria-label="仅查看存在需处理关联的档案"]').trigger('click')
    expect(wrapper.findAll('.connection-card')).toHaveLength(1)
    expect(wrapper.text()).toContain('异常档案')
    expect(wrapper.text()).not.toContain('空闲档案')

    await wrapper.get('[aria-label="仅查看暂未被引用的档案"]').trigger('click')
    expect(wrapper.findAll('.connection-card')).toHaveLength(1)
    expect(wrapper.text()).toContain('空闲档案')
    expect(wrapper.text()).not.toContain('异常档案')

    await wrapper.get('[aria-label="查看全部连接档案"]').trigger('click')
    expect(wrapper.findAll('.connection-card')).toHaveLength(3)
  })
})
