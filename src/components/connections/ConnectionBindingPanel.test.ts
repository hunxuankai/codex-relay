import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ElDialog, ElSelect } from 'element-plus'
import { RelayCommandError } from '../../services/tauri'
import type { ProfileAuthMode } from '../../types/cliProfile'
import type { ConnectionBinding, ConnectionList } from '../../types/connection'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'
import ConnectionBindingPanel from './ConnectionBindingPanel.vue'

const client = vi.hoisted(() => ({
  listConnectionProfiles: vi.fn(), onProvidersChanged: vi.fn(),
  bindCliConnection: vi.fn(), bindGlobalConnection: vi.fn(),
}))
vi.mock('../../services/tauri', async original => ({ ...await original<typeof import('../../services/tauri')>(), ...client }))

const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
const binding = {
  connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary', authMode: 'envKey',
} as const satisfies ConnectionBinding
const catalog: ConnectionList = {
  profiles: [{
    id: 'connection', name: '共享档案', revision: 1,
    baseUrls: [{ id: 'url', name: '主地址', url: 'https://example.test/v1' }],
    apiKeys: [{ id: 'primary', name: '主用' }, { id: 'backup', name: '备用' }],
  }],
  globalBindings: {},
  cliBindings: { one: binding },
  referenceStates: [{ scope: 'cli', target: 'one', connectionId: 'connection', targetName: null, status: 'matched', reasons: [], actualAuthMode: 'envKey', observation: 'current' }],
  modelOptions: [],
  fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
}
const wrappers: Array<{ unmount(): void }> = []
function mountPanel(
  props: Partial<{ target: string; kind: 'cli' | 'global'; authMode: ProfileAuthMode; compact: boolean }> = {},
  attachToBody = false,
) {
  const wrapper = mount(ConnectionBindingPanel, {
    ...(attachToBody ? { attachTo: document.body } : {}),
    props: { target: 'one', kind: 'cli', ...props },
  })
  wrappers.push(wrapper)
  return wrapper
}
async function openBindingDialog(wrapper: ReturnType<typeof mountPanel>) {
  const trigger = wrapper.findAll('button').find(button => ['修改关联', '关联档案'].includes(button.text().trim()))
  expect(trigger, '打开连接档案关联弹窗按钮').toBeDefined()
  await trigger!.trigger('click')
  await flushPromises()
}
function selection(wrapper: ReturnType<typeof mountPanel>, label: string) {
  const control = wrapper.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === label)
  if (!control) throw new Error(`找不到选择框 ${label}`)
  return control
}

describe('连接档案关联摘要与弹窗', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    client.onProvidersChanged.mockResolvedValue(() => {})
    client.listConnectionProfiles.mockResolvedValue(catalog)
  })
  afterEach(() => wrappers.splice(0).forEach(wrapper => wrapper.unmount()))

  it('默认仅展示紧凑关联摘要条，不平铺下拉框，点击按钮打开弹窗', async () => {
    const wrapper = mountPanel({ authMode: 'bearerToken' })
    await flushPromises()
    expect(wrapper.findAllComponents(ElSelect)).toHaveLength(0)
    expect(wrapper.text()).toContain('共享档案')
    expect(wrapper.text()).toContain('主地址')
    expect(wrapper.text()).toContain('主用')
    expect(wrapper.text()).toContain('配置内 Token')
    expect(wrapper.text()).toContain('修改关联')

    await openBindingDialog(wrapper)
    expect(wrapper.getComponent(ElDialog).props('modelValue')).toBe(true)
    expect(wrapper.findAllComponents(ElSelect).length).toBeGreaterThanOrEqual(4)
  })

  it('紧凑关联摘要保留地址、Key 和认证方式，不重复连接档案名称', async () => {
    const wrapper = mountPanel({ compact: true })
    await flushPromises()
    expect(wrapper.text()).toContain('主地址')
    expect(wrapper.text()).toContain('主用')
    expect(wrapper.text()).toContain('环境变量')
    expect(wrapper.text()).not.toContain('共享档案')
    expect(wrapper.text()).toContain('修改关联')
  })
  it('未关联时展示未关联状态与关联档案入口', async () => {
    client.listConnectionProfiles.mockResolvedValue({ ...catalog, cliBindings: {} })
    const wrapper = mountPanel()
    await flushPromises()
    expect(wrapper.findAllComponents(ElSelect)).toHaveLength(0)
    expect(wrapper.text()).toContain('未关联')
    expect(wrapper.text()).toContain('关联档案')
  })

  it('后端核对为配置漂移时摘要与处理入口一致，不显示正常已关联', async () => {
    client.listConnectionProfiles.mockResolvedValue({ ...catalog, referenceStates: [{ scope: 'cli', target: 'one', connectionId: 'connection', targetName: null, status: 'modified', reasons: ['authModeChanged'], actualAuthMode: 'bearerToken', observation: 'changed' }] })
    const wrapper = mountPanel()
    await flushPromises()
    expect(wrapper.classes()).toContain('binding-panel--attention')
    expect(wrapper.text()).toContain('配置已变化')
    expect(wrapper.text()).not.toContain('已关联')
    expect(wrapper.get('[aria-label="处理 one 的连接档案关联"]').text()).toBe('处理关联')
  })

  it('登记存在但缺少核对结果时不显示普通关联，要求刷新核对', async () => {
    client.listConnectionProfiles.mockResolvedValue({ ...catalog, referenceStates: [] })
    const wrapper = mountPanel({ compact: true })
    await flushPromises()
    expect(wrapper.text()).toContain('暂无法核验')
    expect(wrapper.text()).toContain('刷新核对')
    expect(wrapper.text()).not.toContain('修改关联')
  })
  it('原关联连接档案已不存在时说明不可用并要求刷新核对', async () => {
    client.listConnectionProfiles.mockResolvedValue({
      ...catalog,
      cliBindings: { one: { ...binding, connectionId: 'removed-connection' } },
      referenceStates: [{ ...catalog.referenceStates[0]!, connectionId: 'removed-connection', status: 'unavailable', reasons: ['sourceUnavailable'] }],
    })
    const wrapper = mountPanel({ compact: true })
    await flushPromises()
    expect(wrapper.text()).toContain('关联档案不可用')
    expect(wrapper.text()).not.toContain('未关联')
    expect(wrapper.text()).toContain('刷新核对')
  })
  it('读取连接目录失败时提示重试，不误报关联失效', async () => {
    client.listConnectionProfiles.mockRejectedValue(new Error('catalog unavailable'))
    const wrapper = mountPanel({ compact: true })
    await flushPromises()
    expect(wrapper.text()).toContain('关联信息读取失败')
    expect(wrapper.text()).not.toContain('关联档案不可用')
    expect(wrapper.find('[aria-label="重试读取 one 的连接档案"]').exists()).toBe(true)
  })
  it.each([
    { actual: 'bearerToken', stored: 'envKey', help: 'Token 以明文写入当前 Profile' },
    { actual: 'envKey', stored: 'bearerToken', help: 'Key 写入当前 Profile 的专用用户环境变量' },
  ] as const)('实际方式 $actual 优先于关联记录 $stored，读取不写入', async ({ actual, stored, help }) => {
    client.listConnectionProfiles.mockResolvedValue({
      ...catalog, cliBindings: { one: { ...binding, authMode: stored } },
    })
    const wrapper = mountPanel({ authMode: actual })
    await flushPromises()
    await openBindingDialog(wrapper)
    expect(wrapper.getComponent(ProfileAuthModeSelect).props('modelValue')).toBe(actual)
    expect(wrapper.text()).toContain(help)
    expect(client.bindCliConnection).not.toHaveBeenCalled()
    expect(client.bindGlobalConnection).not.toHaveBeenCalled()
  })

  it('晚到的扫描方式和关联刷新保留草稿，显式保存提交用户选择并关闭弹窗', async () => {
    const wrapper = mountPanel({}, true)
    await flushPromises()
    const opener = wrapper.get<HTMLButtonElement>('[aria-label="修改 one 的连接档案"]')
    opener.element.focus()
    await opener.trigger('click')
    await flushPromises()

    const key = selection(wrapper, '选择关联 Key')
    key.vm.$emit('update:modelValue', 'backup')
    key.vm.$emit('change', 'backup')
    const mode = wrapper.getComponent(ProfileAuthModeSelect)
    mode.vm.$emit('update:modelValue', 'bearerToken')
    await flushPromises()

    await wrapper.setProps({ authMode: 'envKey' })
    await flushPromises()
    expect(mode.props('modelValue')).toBe('bearerToken')
    expect(key.props('modelValue')).toBe('backup')

    client.listConnectionProfiles.mockResolvedValue({ ...catalog })
    client.onProvidersChanged.mock.calls[0]![0]()
    await flushPromises()
    expect(mode.props('modelValue')).toBe('bearerToken')
    expect(key.props('modelValue')).toBe('backup')
    expect(client.bindCliConnection).not.toHaveBeenCalled()

    client.bindCliConnection.mockResolvedValue({
      ...catalog, cliBindings: { one: { ...binding, apiKeyId: 'backup', authMode: 'bearerToken' } },
    })
    await wrapper.findAll('button').find(button => button.text().trim() === '保存关联')!.trigger('click')
    await flushPromises()
    expect(client.bindCliConnection).toHaveBeenCalledWith({
      target: 'one', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'backup',
      authMode: 'bearerToken', expectedFiles: catalog.fingerprints,
    })
    expect(wrapper.emitted('saved')).toHaveLength(1)
    expect(wrapper.getComponent(ElDialog).props('modelValue')).toBe(false)
    expect(document.activeElement).toBe(opener.element)
  })

  it('取消关闭弹窗后丢弃未保存草稿并恢复焦点', async () => {
    const wrapper = mountPanel({ authMode: 'envKey' }, true)
    await flushPromises()
    const opener = wrapper.get<HTMLButtonElement>('[aria-label="修改 one 的连接档案"]')
    opener.element.focus()
    await opener.trigger('click')
    await flushPromises()

    const key = selection(wrapper, '选择关联 Key')
    key.vm.$emit('update:modelValue', 'backup')
    key.vm.$emit('change', 'backup')
    await flushPromises()

    await wrapper.findAll('button').find(button => button.text().trim() === '取消')!.trigger('click')
    await flushPromises()
    expect(wrapper.getComponent(ElDialog).props('modelValue')).toBe(false)
    expect(document.activeElement).toBe(opener.element)

    await openBindingDialog(wrapper)
    expect(selection(wrapper, '选择关联 Key').props('modelValue')).toBe('primary')
  })

  it('未编辑时晚到的实际方式会更新选择和说明，保留关联地址与 Key', async () => {
    const wrapper = mountPanel()
    await flushPromises()
    await openBindingDialog(wrapper)
    expect(wrapper.getComponent(ProfileAuthModeSelect).props('modelValue')).toBe('envKey')
    await wrapper.setProps({ authMode: 'bearerToken' })
    await flushPromises()
    expect(wrapper.getComponent(ProfileAuthModeSelect).props('modelValue')).toBe('bearerToken')
    expect(wrapper.text()).toContain('Token 以明文写入当前 Profile')
    expect(selection(wrapper, '选择连接档案').props('modelValue')).toBe('connection')
    expect(selection(wrapper, '选择关联地址').props('modelValue')).toBe('url')
    expect(selection(wrapper, '选择关联 Key').props('modelValue')).toBe('primary')
    expect(client.bindCliConnection).not.toHaveBeenCalled()
  })

  it.each([
    { stored: 'envKey', expected: 'envKey' },
    { stored: 'bearerToken', expected: 'bearerToken' },
    { stored: undefined, expected: 'bearerToken' },
  ] as const)('扫描结果缺失时按绑定 $stored 或默认值回填 $expected', async ({ stored, expected }) => {
    client.listConnectionProfiles.mockResolvedValue({
      ...catalog, cliBindings: stored ? { one: { ...binding, authMode: stored } } : {},
    })
    const wrapper = mountPanel()
    await flushPromises()
    await openBindingDialog(wrapper)
    expect(wrapper.getComponent(ProfileAuthModeSelect).props('modelValue')).toBe(expected)
  })

  it('只编辑 Key 后也保留草稿认证方式，扫描更新不清空选择', async () => {
    const wrapper = mountPanel({ authMode: 'envKey' })
    await flushPromises()
    await openBindingDialog(wrapper)
    const key = selection(wrapper, '选择关联 Key')
    key.vm.$emit('update:modelValue', 'backup')
    key.vm.$emit('change', 'backup')
    await flushPromises()
    await wrapper.setProps({ authMode: 'bearerToken' })
    await flushPromises()
    expect(wrapper.getComponent(ProfileAuthModeSelect).props('modelValue')).toBe('envKey')
    expect(key.props('modelValue')).toBe('backup')
    expect(client.bindCliConnection).not.toHaveBeenCalled()
  })

  it('切换目标会丢弃上个目标的草稿，读取新目标的关联与实际方式', async () => {
    client.listConnectionProfiles.mockImplementation(async () => ({
      ...catalog, cliBindings: {
        ...catalog.cliBindings, two: { ...binding, apiKeyId: 'backup', authMode: 'envKey' },
      },
      referenceStates: [...catalog.referenceStates, { ...catalog.referenceStates[0]!, target: 'two' }],
    }))
    const wrapper = mountPanel({ authMode: 'bearerToken' })
    await flushPromises()
    await openBindingDialog(wrapper)
    wrapper.getComponent(ProfileAuthModeSelect).vm.$emit('update:modelValue', 'envKey')
    await flushPromises()
    await wrapper.setProps({ target: 'two' })
    await flushPromises()
    expect(wrapper.attributes('aria-label')).toBe('two 的连接档案关联')
    await openBindingDialog(wrapper)
    expect(wrapper.getComponent(ProfileAuthModeSelect).props('modelValue')).toBe('bearerToken')
    expect(selection(wrapper, '选择关联 Key').props('modelValue')).toBe('backup')
    expect(client.bindCliConnection).not.toHaveBeenCalled()
  })

  it('切换全局关联会重置草稿，不展示或提交 CLI 认证方式', async () => {
    const globalCatalog: ConnectionList = {
      ...catalog, globalBindings: { one: { ...binding, apiKeyId: 'backup' } },
      referenceStates: [...catalog.referenceStates, { ...catalog.referenceStates[0]!, scope: 'global' }],
    }
    client.listConnectionProfiles.mockImplementation(async () => ({ ...globalCatalog }))
    client.bindGlobalConnection.mockResolvedValue(globalCatalog)
    const wrapper = mountPanel({ authMode: 'bearerToken' })
    await flushPromises()
    await openBindingDialog(wrapper)
    wrapper.getComponent(ProfileAuthModeSelect).vm.$emit('update:modelValue', 'envKey')
    await flushPromises()
    await wrapper.setProps({ kind: 'global' })
    await flushPromises()
    await openBindingDialog(wrapper)
    expect(wrapper.findComponent(ProfileAuthModeSelect).exists()).toBe(false)
    expect(selection(wrapper, '选择关联 Key').props('modelValue')).toBe('backup')
    await wrapper.findAll('button').find(button => button.text().trim() === '保存关联')!.trigger('click')
    await flushPromises()
    expect(client.bindGlobalConnection).toHaveBeenCalledWith({
      target: 'one', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'backup',
      expectedFiles: catalog.fingerprints,
    })
    expect(client.bindCliConnection).not.toHaveBeenCalled()
  })

  it('冲突保存失败后保持弹窗打开并保留草稿和错误提示，不报告保存成功', async () => {
    client.bindCliConnection.mockRejectedValue(new RelayCommandError(
      'EXTERNAL_MODIFICATION_CONFLICT', '关联已变化，请刷新后核对。',
    ))
    const wrapper = mountPanel({ authMode: 'envKey' })
    await flushPromises()
    await openBindingDialog(wrapper)
    const key = selection(wrapper, '选择关联 Key')
    key.vm.$emit('update:modelValue', 'backup')
    key.vm.$emit('change', 'backup')
    wrapper.getComponent(ProfileAuthModeSelect).vm.$emit('update:modelValue', 'bearerToken')
    await flushPromises()
    await wrapper.findAll('button').find(button => button.text().trim() === '保存关联')!.trigger('click')
    await flushPromises()
    expect(wrapper.getComponent(ElDialog).props('modelValue')).toBe(true)
    expect(wrapper.get('[role="alert"]').text()).toContain('关联已变化，请刷新后核对。')
    expect(wrapper.emitted('saved')).toBeUndefined()
    client.listConnectionProfiles.mockResolvedValue({ ...catalog })
    client.onProvidersChanged.mock.calls[0]![0]()
    await flushPromises()
    expect(wrapper.getComponent(ProfileAuthModeSelect).props('modelValue')).toBe('bearerToken')
    expect(key.props('modelValue')).toBe('backup')
  })
})
