import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ElCheckbox, ElSelect } from 'element-plus'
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

  it('区分受管模型分组、外部同名文件与大小写差异，并在应用前给出明确引导', async () => {
    client.listCliModelGroups.mockResolvedValue([
      {
        authMode: 'bearerToken',
        profileName: 'xingchi',
        connectionId: 'connection',
        baseUrlId: 'url',
        keyIds: ['one'],
        models: ['vendor/model'],
        initialModel: 'vendor/model',
        fetchedAt: '2026-12-08',
        revision: 1,
        stale: false,
        keyName: 'Key 一',
      },
    ])
    const wrapper = mount(ModelDiscoveryPanel, {
      props: { existingProfileNames: ['xingchi', 'xingchi2'] },
    })
    await flushPromises()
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
    await select('选择组内 Key', 'one')
    await select('选择分组模型', 'vendor/model')

    const apply = () => wrapper.findAll('button').find(item => item.text() === '应用分组')!
    const nameInput = () => wrapper.get('input[aria-label="分组 group 的 Profile 名称"]')

    // 自动匹配已有受管分组 xingchi，未勾选确认时禁止应用并提示
    expect(wrapper.text()).toContain('确认更新已有受管 Profile「xingchi」')
    expect(apply().attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('请勾选该组的“确认更新已有受管 Profile”或改名')

    // 输入外部/非模型分组受管文件名 xingchi2：隐藏更新复选框并明确要求改名
    await nameInput().setValue('xingchi2')
    await flushPromises()
    expect(wrapper.text()).toContain('不属于模型分组受管配置，无法直接覆盖')
    expect(wrapper.findAllComponents(ElCheckbox).some(box => box.text().includes('确认更新已有受管 Profile'))).toBe(false)
    expect(apply().attributes('disabled')).toBeDefined()

    // 输入大小写不同的受管名 XingChi：支持一键改回原名，仍要求显式勾选更新
    await nameInput().setValue('XingChi')
    await flushPromises()
    expect(wrapper.text()).toContain('已有受管分组')
    await wrapper.findAll('button').find(item => item.text().includes('改用原名称「xingchi」'))!.trigger('click')
    await flushPromises()
    expect((nameInput().element as HTMLInputElement).value).toBe('xingchi')
    expect(apply().attributes('disabled')).toBeDefined()

    // 显式勾选确认更新后允许应用并传 reuseExisting: true
    const confirmBox = wrapper.findAllComponents(ElCheckbox).find(box => box.text().includes('确认更新已有受管 Profile「xingchi」'))!
    confirmBox.vm.$emit('update:modelValue', true)
    await flushPromises()
    expect(apply().attributes('disabled')).toBeUndefined()
    await apply().trigger('click')
    await flushPromises()
    expect(client.prepareCliModelGroups).toHaveBeenCalledWith({
      batchId: 'batch',
      choices: [{ groupId: 'group', profileName: 'xingchi', keyId: 'one', model: 'vendor/model', reuseExisting: true, authMode: 'bearerToken' }],
    })
    wrapper.unmount()
  })

  it('同批次多个分组名称重复时在卡片和底部提示并阻止应用', async () => {
    client.startCliModelDiscovery.mockResolvedValue({
      id: 'batch-dup',
      connectionId: 'connection',
      baseUrlId: 'url',
      revision: 1,
      fetchedAt: '2026-12-08',
      running: false,
      stale: false,
      results: [
        { keyId: 'one', keyName: 'Key 一', status: 'success', models: ['model-a'], message: null },
        { keyId: 'two', keyName: 'Key 二', status: 'success', models: ['model-b'], message: null },
      ],
      groups: [
        { id: 'g1', keyIds: ['one'], models: ['model-a'] },
        { id: 'g2', keyIds: ['two'], models: ['model-b'] },
      ],
    })
    const wrapper = mount(ModelDiscoveryPanel)
    await flushPromises()
    const selects = () => wrapper.findAllComponents(ElSelect)
    selects().find(item => item.props('ariaLabel') === '选择获取模型的连接档案')!.vm.$emit('update:modelValue', 'connection')
    await flushPromises()
    selects().find(item => item.props('ariaLabel') === '选择获取模型的地址')!.vm.$emit('update:modelValue', 'url')
    await flushPromises()
    await wrapper.findAll('button').find(item => item.text() === '获取所有 Key 的模型')!.trigger('click')
    await flushPromises()

    await wrapper.get('input[aria-label="分组 g1 的 Profile 名称"]').setValue('shared-name')
    await wrapper.get('input[aria-label="分组 g2 的 Profile 名称"]').setValue('Shared-Name')
    const keySelects = selects().filter(item => item.props('ariaLabel') === '选择组内 Key')
    const modelSelects = selects().filter(item => item.props('ariaLabel') === '选择分组模型')
    keySelects[0]!.vm.$emit('update:modelValue', 'one')
    keySelects[1]!.vm.$emit('update:modelValue', 'two')
    modelSelects[0]!.vm.$emit('update:modelValue', 'model-a')
    modelSelects[1]!.vm.$emit('update:modelValue', 'model-b')
    await flushPromises()

    expect(wrapper.text()).toContain('与本批次其他分组的 Profile 名称重复')
    const apply = wrapper.findAll('button').find(item => item.text() === '应用分组')!
    expect(apply.attributes('disabled')).toBeDefined()
    expect(client.prepareCliModelGroups).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('同模型组包含多把 Key 时支持一键按 Key 拆分并行生成多个独立 Profile', async () => {
    client.prepareCliModelGroups.mockResolvedValue({ id: 'plan-parallel', profileNames: ['slot-one', 'slot-two'] })
    client.applyCliModelGroups.mockResolvedValue([
      {
        authMode: 'bearerToken',
        profileName: 'slot-one',
        connectionId: 'connection',
        baseUrlId: 'url',
        keyIds: ['one', 'two'],
        models: ['vendor/model'],
        initialModel: 'vendor/model',
        fetchedAt: '2026-12-08',
        revision: 1,
        stale: false,
        keyName: 'Key 一',
      },
      {
        authMode: 'bearerToken',
        profileName: 'slot-two',
        connectionId: 'connection',
        baseUrlId: 'url',
        keyIds: ['one', 'two'],
        models: ['vendor/model'],
        initialModel: 'vendor/model',
        fetchedAt: '2026-12-08',
        revision: 1,
        stale: false,
        keyName: 'Key 二',
      },
    ])

    const wrapper = mount(ModelDiscoveryPanel)
    await flushPromises()
    const select = async (label: string, value: string) => {
      const control = wrapper.findAllComponents(ElSelect).find((item) => item.props('ariaLabel') === label)
      if (!control) throw new Error(`找不到选择框 ${label}`)
      control.vm.$emit('update:modelValue', value)
      await flushPromises()
    }
    await select('选择获取模型的连接档案', 'connection')
    await select('选择获取模型的地址', 'url')
    await wrapper.findAll('button').find((item) => item.text() === '获取所有 Key 的模型')!.trigger('click')
    await flushPromises()

    // 一键按 Key 拆分并行
    await wrapper.findAll('button').find((item) => item.text().includes('按 Key 拆分并行'))!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('并行生成 2 个独立 Profile')

    await wrapper.get('input[aria-label="分组 group 第 1 项的 Profile 名称"]').setValue('slot-one')
    await wrapper.get('input[aria-label="分组 group 第 2 项的 Profile 名称"]').setValue('slot-two')
    await flushPromises()

    const apply = wrapper.findAll('button').find((item) => item.text() === '应用分组')!
    expect(apply.attributes('disabled')).toBeUndefined()
    await apply.trigger('click')
    await flushPromises()

    expect(client.prepareCliModelGroups).toHaveBeenCalledWith({
      batchId: 'batch',
      choices: [
        { groupId: 'group', profileName: 'slot-one', keyId: 'one', model: 'vendor/model', reuseExisting: false, authMode: 'bearerToken' },
        { groupId: 'group', profileName: 'slot-two', keyId: 'two', model: 'vendor/model', reuseExisting: false, authMode: 'bearerToken' },
      ],
    })
    expect(wrapper.emitted('applied')).toHaveLength(1)
    wrapper.unmount()
  })
})
