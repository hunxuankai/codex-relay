import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ElSelect } from 'element-plus'
import ModelDiscoveryPanel from './ModelDiscoveryPanel.vue'

const client = vi.hoisted(() => ({
  listConnectionProfiles: vi.fn(), onProvidersChanged: vi.fn(),
  startCliModelDiscovery: vi.fn(), getCliModelDiscovery: vi.fn(), cancelCliModelDiscovery: vi.fn(),
  listCliModelGroups: vi.fn(), prepareCliModelGroups: vi.fn(), applyCliModelGroups: vi.fn(),
  getCliModelGroupCommand: vi.fn(),
}))
vi.mock('../../services/tauri', async original => ({ ...await original<typeof import('../../services/tauri')>(), ...client }))

describe('模型分组面板', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    client.onProvidersChanged.mockResolvedValue(() => {})
    client.listConnectionProfiles.mockResolvedValue({ profiles: [{ id: 'connection', name: '共享档案', baseUrls: [{ id: 'url', name: '主地址', url: 'https://example.test/v1' }], apiKeys: [{ id: 'one', name: 'Key 一' }, { id: 'two', name: 'Key 二' }], revision: 1 }], globalBindings: {}, cliBindings: {}, fingerprints: {} })
    client.listCliModelGroups.mockResolvedValue([])
    client.startCliModelDiscovery.mockResolvedValue({ id: 'batch', connectionId: 'connection', baseUrlId: 'url', revision: 1, fetchedAt: '2026-12-08', running: false, stale: false, results: [{ keyId: 'one', keyName: 'Key 一', status: 'success', models: ['vendor/model'], message: null }, { keyId: 'two', keyName: 'Key 二', status: 'success', models: ['vendor/model'], message: null }], groups: [{ id: 'group', keyIds: ['one', 'two'], models: ['vendor/model'] }] })
    client.prepareCliModelGroups.mockResolvedValue({ id: 'plan', profileNames: ['launch'] })
    client.applyCliModelGroups.mockResolvedValue([{ profileName: 'launch', connectionId: 'connection', baseUrlId: 'url', keyIds: ['one', 'two'], models: ['vendor/model'], initialModel: 'vendor/model', fetchedAt: '2026-12-08', revision: 1, stale: false, keyName: 'Key 二' }])
    client.getCliModelGroupCommand.mockResolvedValue('codex -p launch -m vendor/model')
    vi.stubGlobal('navigator', { clipboard: { writeText: vi.fn().mockResolvedValue(undefined) } })
  })
  afterEach(() => vi.unstubAllGlobals())

  it('显式获取、手选组内 Key 和模型后统一应用，复制不再次保存', async () => {
    const wrapper = mount(ModelDiscoveryPanel)
    await flushPromises()
    expect(client.startCliModelDiscovery).not.toHaveBeenCalled()
    const select = async (label: string, value: string) => {
      const control = wrapper.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === label)
      if (!control) throw new Error(`找不到选择框 ${label}`)
      control.vm.$emit('update:modelValue', value)
      await flushPromises()
    }
    await select('选择获取模型的连接档案', 'connection')
    await select('选择获取模型的地址', 'url')
    await wrapper.findAll('button').find(item => item.text() === '获取所有 Key 的模型')!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('1 个模型 · 2 把 Key')
    expect(client.applyCliModelGroups).not.toHaveBeenCalled()
    const apply = () => wrapper.findAll('button').find(item => item.text() === '应用分组')!
    expect(apply().attributes('disabled')).toBeDefined()
    await wrapper.get('input[aria-label="分组 group 的 Profile 名称"]').setValue('launch')
    await select('选择组内 Key', 'two')
    await select('选择分组模型', 'vendor/model')
    await apply().trigger('click')
    await flushPromises()
    expect(client.prepareCliModelGroups).toHaveBeenCalledWith({ batchId: 'batch', choices: [{ groupId: 'group', profileName: 'launch', keyId: 'two', model: 'vendor/model', reuseExisting: false, authMode: 'bearerToken' }] })
    expect(wrapper.emitted('applied')).toHaveLength(1)
    await wrapper.get('[aria-label="复制分组 launch 的启动命令"]').trigger('click')
    await flushPromises()
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith('codex -p launch -m vendor/model')
    expect(client.applyCliModelGroups).toHaveBeenCalledOnce()
    wrapper.unmount()
  })
})
