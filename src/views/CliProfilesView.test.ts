import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ElCheckbox, ElSelect } from 'element-plus'
import ConnectionBindingPanel from '../components/connections/ConnectionBindingPanel.vue'
import CliProfileModelDialog from '../components/connections/CliProfileModelDialog.vue'
import { RelayCommandError } from '../services/tauri'
import type { CliProfileList } from '../types/cliProfile'
import type { SavedCliModelOptions } from '../types/connection'
import type { ConnectionList } from '../types/connection'
import CliProfilesView from './CliProfilesView.vue'

const commands = vi.hoisted(() => ({
  listCliProfiles: vi.fn(),
  prepareProfileKeyEdit: vi.fn(),
  keepProfileKey: vi.fn(),
  saveProfileKey: vi.fn(),
  applyProfileProviderKey: vi.fn(),
  openProfileEnvironmentSettings: vi.fn(),
  openCliProfileFile: vi.fn(),
  reorderCliProfiles: vi.fn(),
  listConnectionProfiles: vi.fn(),
  bindCliConnection: vi.fn(),
  createCliProfiles: vi.fn(),
  deleteCliProfile: vi.fn(),
  updateCliProfileModelOptions: vi.fn(),
  fetchCliProfileModels: vi.fn(),
  applyCliProfileModel: vi.fn(),
  applyCliProfileReasoningEffort: vi.fn(),
  onProvidersChanged: vi.fn(),
}))

vi.mock('../services/tauri', async (importOriginal) => ({
  ...await importOriginal<typeof import('../services/tauri')>(),
  ...commands,
}))

const inventory = {
  codexHome: 'C:\\safe-test\\codex',
  pendingWrite: false,
  profiles: [
    {
      name: 'agentrouter', command: 'codex -p agentrouter', model: 'regional-custom-model', modelSource: 'profile',
      reasoningEffort: 'high', reasoningEffortSource: 'profile', reasoningEffortOptions: ['none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'ultra'],
      providerId: 'regional-route',
      host: 'regional.example.test', variable: 'REGIONAL_API_KEY', inheritsDefault: false,
      problem: null, keyStatus: { authMode: 'envKey', presence: 'notDetected', matchedKeyName: null, inherited: false, shadowedToken: false, user: 'notDetected', relayProcess: 'set', matchedUserKeyName: null, restriction: null, sharedWith: [] },
    },
    {
      name: 'qiandao', command: 'codex -p qiandao', model: 'global-default-model', modelSource: 'default',
      reasoningEffort: 'medium', reasoningEffortSource: 'default', reasoningEffortOptions: ['low', 'medium', 'high', 'xhigh', 'max'],
      providerId: 'shared-route',
      host: 'shared.example.test', variable: 'SHARED_TOKEN', inheritsDefault: true,
      problem: null, keyStatus: { authMode: 'envKey', presence: 'set', matchedKeyName: '共享备用', inherited: true, shadowedToken: false, user: 'set', relayProcess: 'unavailable', matchedUserKeyName: '共享备用', restriction: 'sharedVariable', sharedWith: ['全局配置'] },
    },
  ],
} as const satisfies CliProfileList

const edit = {
  authMode: 'envKey', currentAuthMode: 'envKey', canKeepCurrentKey: false, createsLocalProvider: false, isolatesVariable: false,
  profileName: 'agentrouter', providerId: 'regional-route', host: 'regional.example.test',
  variable: 'REGIONAL_API_KEY', token: 'edit-token', replacesValue: false, relayProcessHasValue: true,
  providerKeys: [],
} as const

const draft = 'test-key-profile-ui-not-real'
const writeText = vi.fn()

describe('CLI Profiles', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    commands.listCliProfiles.mockResolvedValue(inventory)
    commands.prepareProfileKeyEdit.mockResolvedValue(edit)
    commands.openProfileEnvironmentSettings.mockResolvedValue(undefined)
    commands.openCliProfileFile.mockResolvedValue(undefined)
    commands.listConnectionProfiles.mockResolvedValue({ profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [], fingerprints: {} })
    commands.onProvidersChanged.mockResolvedValue(() => {})
    writeText.mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { clipboard: { writeText } })
  })

  afterEach(() => vi.unstubAllGlobals())

  it('引用定位只聚焦一次，刷新扫描不抢走工具栏焦点', async () => {
    const wrapper = mount(CliProfilesView, { attachTo: document.body, props: { focusProfileName: 'agentrouter' } })
    await flushPromises()
    expect(document.activeElement).toBe(wrapper.get('[aria-label="CLI Profile agentrouter"]').element)
    const refresh = wrapper.findAll('button').find(button => button.text() === '刷新')!
    commands.listCliProfiles.mockResolvedValue({ ...inventory, profiles: inventory.profiles.map(profile => ({ ...profile })) })
    refresh.element.focus()
    await refresh.trigger('click')
    await flushPromises()
    expect(document.activeElement).toBe(refresh.element)
    await wrapper.setProps({ focusProfileName: null })
    await wrapper.setProps({ focusProfileName: 'agentrouter' })
    await flushPromises()
    expect(document.activeElement).toBe(wrapper.get('[aria-label="CLI Profile agentrouter"]').element)
    wrapper.unmount()
  })

  it('配置内 Token 使用对应编辑目标和生效提示，不展示环境变量状态', async () => {
    commands.listCliProfiles.mockResolvedValue({
      ...inventory,
      profiles: [{ ...inventory.profiles[0], variable: null, keyStatus: {
        authMode: 'bearerToken', presence: 'set', matchedKeyName: '直接主用', inherited: false,
        shadowedToken: false, restriction: null, sharedWith: [],
      } }],
    })
    commands.prepareProfileKeyEdit.mockResolvedValue({
      ...edit, authMode: 'bearerToken', currentAuthMode: 'bearerToken', variable: '',
      canKeepCurrentKey: true, createsLocalProvider: false, isolatesVariable: false,
    })
    commands.saveProfileKey.mockResolvedValue({ authMode: 'bearerToken', windowsNotified: false })
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    const card = wrapper.get('[aria-label="CLI Profile agentrouter"]')
    expect(card.text()).toContain('配置内 Token')
    expect(card.text()).toContain('直接主用')
    expect(card.text()).not.toContain('Windows 用户变量')
    await card.get('[aria-label="更换 agentrouter 的 Key"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[aria-label="设置 Profile Key"]').text()).toContain('agentrouter.config.toml')
    await wrapper.get('[name="profile-new-key"]').setValue(draft)
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(commands.saveProfileKey).toHaveBeenCalledWith({ profileName: edit.profileName, token: edit.token, newKey: draft })
    expect(wrapper.text()).toContain('在原终端重新启动 Codex')
    expect(wrapper.text()).not.toContain('未确认系统刷新通知')
    expect(wrapper.html()).not.toContain(draft)
    wrapper.unmount()
  })

  it('切换认证先清空草稿并重新准备，明确保存才沿用当前 Key', async () => {
    commands.prepareProfileKeyEdit.mockResolvedValueOnce(edit).mockResolvedValue({
      ...edit, token: 'token-mode-edit', authMode: 'bearerToken', canKeepCurrentKey: true, createsLocalProvider: true,
    })
    commands.keepProfileKey.mockResolvedValue({ authMode: 'bearerToken', windowsNotified: false })
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    await wrapper.get('[aria-label="设置 agentrouter 的 Key"]').trigger('click')
    await flushPromises()
    await wrapper.get('[name="profile-new-key"]').setValue(draft)
    const select = wrapper.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === '选择认证方式')!
    select.vm.$emit('update:modelValue', 'bearerToken')
    await flushPromises()
    expect(commands.prepareProfileKeyEdit).toHaveBeenLastCalledWith('agentrouter', 'bearerToken')
    expect(wrapper.get<HTMLInputElement>('[name="profile-new-key"]').element.value).toBe('')
    expect(commands.keepProfileKey).not.toHaveBeenCalled()
    expect(commands.saveProfileKey).not.toHaveBeenCalled()
    await wrapper.findAll('button').find(button => button.text() === '沿用当前 Key 并保存方式')!.trigger('click')
    await flushPromises()
    expect(commands.keepProfileKey).toHaveBeenCalledWith('agentrouter', 'token-mode-edit')
    expect(wrapper.html()).not.toContain(draft)
    wrapper.unmount()
  })

  it.each(['set', 'notDetected'] as const)('已关联 Profile 在用户变量为 %s 时引导改选档案 Key', async (user) => {
    commands.listCliProfiles.mockResolvedValue({
      ...inventory,
      profiles: [{
        ...inventory.profiles[0],
        keyStatus: { ...inventory.profiles[0].keyStatus, user, restriction: 'connectionManaged' },
      }, inventory.profiles[1]],
    })
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    const card = wrapper.get('[aria-label="CLI Profile agentrouter"]')
    expect(card.text()).toContain('Key 由连接档案管理，请在下方点击“修改关联”切换 Key 并保存。')
    expect(card.find('[aria-label="设置 agentrouter 的 Key"]').exists()).toBe(false)
    expect(card.find('[aria-label="更换 agentrouter 的 Key"]').exists()).toBe(false)
    expect(card.get('[aria-label="agentrouter 的连接档案关联"]').text()).toContain('关联档案')
    await card.get('[aria-label="复制 agentrouter 的启动命令"]').trigger('click')
    expect(writeText).toHaveBeenCalledWith('codex -p agentrouter')
    expect(commands.prepareProfileKeyEdit).not.toHaveBeenCalled()
    expect(commands.saveProfileKey).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('已关联 Token Profile 的状态和关联方式都按扫描结果展示', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    commands.listConnectionProfiles.mockResolvedValue({
      profiles: [{
        id: 'connection', name: '共享档案', revision: 1,
        baseUrls: [{ id: 'url', name: '主地址', url: 'https://vendor.example.test/v1' }],
        apiKeys: [{ id: 'primary', name: '主用' }],
      }],
      globalBindings: {},
      cliBindings: { agentrouter: { connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary', authMode: 'envKey' } },
      referenceStates: [{ scope: 'cli', target: 'agentrouter', connectionId: 'connection', targetName: null, status: 'modified', reasons: ['authModeChanged'], actualAuthMode: 'bearerToken', observation: 'changed' }],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    } satisfies ConnectionList)
    commands.listCliProfiles.mockResolvedValue({
      ...inventory,
      profiles: [{ ...inventory.profiles[0], variable: null, keyStatus: {
        authMode: 'bearerToken', presence: 'set', matchedKeyName: '主用', inherited: false,
        shadowedToken: false, restriction: 'connectionManaged', sharedWith: [],
      } }],
    } satisfies CliProfileList)
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    const card = wrapper.get('[aria-label="CLI Profile agentrouter"]')
    expect(card.text()).toContain('当前 Key（配置内 Token）：主用')
    const panel = wrapper.getComponent(ConnectionBindingPanel)
    expect(wrapper.get('[aria-label="连接档案分组：共享档案"]').text()).toContain('共享档案')
    expect(panel.text()).toContain('主地址')
    expect(panel.text()).not.toContain('共享档案')
    expect(panel.text()).toContain('配置内 Token')
    expect(panel.text()).toContain('配置已变化')
    expect(panel.get('[aria-label="处理 agentrouter 的连接档案关联"]').text()).toBe('处理关联')
    expect(commands.bindCliConnection).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('已关联 Profile 通过关联弹窗换 Key 并刷新，不进入独立 Key 编辑', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: 0, sha256: '' }
    const connection: ConnectionList = {
      profiles: [{
        id: 'connection', name: '共享档案', revision: 1,
        baseUrls: [{ id: 'url', name: '主地址', url: 'https://vendor.example.test/v1' }],
        apiKeys: [{ id: 'primary', name: '主用' }, { id: 'backup', name: '备用' }],
      }],
      globalBindings: {},
      cliBindings: { agentrouter: { connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary', authMode: 'envKey' } },
      referenceStates: [{ scope: 'cli', target: 'agentrouter', connectionId: 'connection', targetName: null, status: 'matched', reasons: [], actualAuthMode: 'envKey', observation: 'current' }],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    commands.listConnectionProfiles.mockResolvedValue(connection)
    commands.listCliProfiles.mockResolvedValue({
      ...inventory,
      profiles: [{
        ...inventory.profiles[0],
        keyStatus: { ...inventory.profiles[0].keyStatus, restriction: 'connectionManaged' },
      }],
    })
    commands.bindCliConnection.mockResolvedValue({
      ...connection,
      cliBindings: { agentrouter: { ...connection.cliBindings.agentrouter, apiKeyId: 'backup' } },
    })
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    const panel = wrapper.getComponent(ConnectionBindingPanel)
    await panel.get('[aria-label="修改 agentrouter 的连接档案"]').trigger('click')
    await flushPromises()
    const key = panel.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === '选择关联 Key')!
    expect(key.props('modelValue')).toBe('primary')
    key.vm.$emit('update:modelValue', 'backup')
    key.vm.$emit('change', 'backup')
    const mode = panel.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === '选择关联认证方式')!
    mode.vm.$emit('update:modelValue', 'bearerToken')
    await flushPromises()
    await panel.findAll('button').find(item => item.text().trim() === '保存关联')!.trigger('click')
    await flushPromises()
    expect(commands.bindCliConnection).toHaveBeenCalledWith({
      target: 'agentrouter', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'backup', authMode: 'bearerToken',
      expectedFiles: connection.fingerprints,
    })
    expect(panel.text()).toContain('备用')
    expect(commands.listCliProfiles).toHaveBeenCalledTimes(2)
    expect(commands.prepareProfileKeyEdit).not.toHaveBeenCalled()
    expect(commands.saveProfileKey).not.toHaveBeenCalled()
    expect(commands.applyProfileProviderKey).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('显示 Profile 自有模型和继承的默认模型来源', async () => {
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    const profileModel = wrapper.get('[aria-label="CLI Profile agentrouter"]')
    const inheritedModel = wrapper.get('[aria-label="CLI Profile qiandao"]')
    expect(profileModel.text()).toContain('当前模型：regional-custom-model')
    expect(profileModel.text()).not.toContain('模型继承默认配置')
    expect(inheritedModel.text()).toContain('当前模型：global-default-model')
    expect(inheritedModel.text()).toContain('模型继承默认配置')
    wrapper.unmount()
  })

  it('区分未设置模型和无法安全显示的模型', async () => {
    commands.listCliProfiles.mockResolvedValue({
      ...inventory,
      profiles: [
        { ...inventory.profiles[0], model: null, modelSource: 'unset' },
        { ...inventory.profiles[1], model: null, modelSource: 'unavailable' },
      ],
    })
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    expect(wrapper.get('[aria-label="CLI Profile agentrouter"]').text()).toContain('默认模型：未设置')
    expect(wrapper.get('[aria-label="CLI Profile qiandao"]').text()).toContain('模型配置无法安全显示')
    wrapper.unmount()
  })

  it('lists native launch commands and explains read-only and process status', async () => {
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    expect(wrapper.text()).toContain(inventory.codexHome)
    expect(wrapper.text()).toContain('仅当前 Relay 进程可见')
    expect(wrapper.text()).toContain('继承默认配置')
    expect(wrapper.text()).toContain('共享变量：全局配置')
    expect(wrapper.text()).toContain('无法检测')
    expect(wrapper.find('[aria-label="更换 qiandao 的 Key"]').exists()).toBe(true)
    await wrapper.get('[aria-label="复制 agentrouter 的启动命令"]').trigger('click')
    await wrapper.get('[aria-label="复制 qiandao 的启动命令"]').trigger('click')
    await wrapper.get('[aria-label="复制 qiandao 的变量名"]').trigger('click')
    expect(writeText.mock.calls.map(([value]) => value)).toEqual([
      'codex -p agentrouter', 'codex -p qiandao', 'SHARED_TOKEN',
    ])
    await wrapper.get('[aria-label="打开 Windows 环境变量"]').trigger('click')
    expect(commands.openProfileEnvironmentSettings).toHaveBeenCalledOnce()
    expect(commands.prepareProfileKeyEdit).not.toHaveBeenCalled()
    expect(commands.saveProfileKey).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('按连接档案合并关联入口，并将未关联入口放入独立分组', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const connectionCatalog: ConnectionList = {
      profiles: [{
        id: 'shared-connection', name: '共享档案', revision: 1,
        baseUrls: [{ id: 'url', name: '主地址', url: 'https://vendor.example.test/v1' }],
        apiKeys: [{ id: 'primary', name: '主用' }, { id: 'backup', name: '备用' }],
      }],
      globalBindings: {},
      cliBindings: {
        agentrouter: { connectionId: 'shared-connection', baseUrlId: 'url', apiKeyId: 'primary', authMode: 'envKey' },
        qiandao: { connectionId: 'shared-connection', baseUrlId: 'url', apiKeyId: 'backup', authMode: 'bearerToken' },
      },
      referenceStates: [],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    commands.listConnectionProfiles.mockResolvedValue(connectionCatalog)
    commands.listCliProfiles.mockResolvedValue({
      ...inventory,
      profiles: [...inventory.profiles, { ...inventory.profiles[0], name: 'local', command: 'codex -p local' }],
    })

    const wrapper = mount(CliProfilesView)
    await flushPromises()

    const sharedGroup = wrapper.get('[aria-label="连接档案分组：共享档案"]')
    const unlinkedGroup = wrapper.get('[aria-label="连接档案分组：未关联连接档案"]')
    expect(wrapper.findAll('[aria-label^="连接档案分组："]')).toHaveLength(2)
    expect(sharedGroup.find('[aria-label="CLI Profile agentrouter"]').text()).toContain('主用')
    expect(sharedGroup.find('[aria-label="CLI Profile qiandao"]').text()).toContain('备用')
    expect(sharedGroup.findAll('[aria-label^="CLI Profile "]')).toHaveLength(2)
    expect(unlinkedGroup.findAll('[aria-label^="CLI Profile "]')).toHaveLength(1)
    expect(unlinkedGroup.text()).toContain('codex -p local')
    wrapper.unmount()
  })
  it('shows the Windows user key name and updates matches on refresh', async () => {
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    const agentrouter = wrapper.get('[aria-label="CLI Profile agentrouter"]')
    const qiandao = wrapper.get('[aria-label="CLI Profile qiandao"]')
    expect(agentrouter.text()).not.toContain('当前 Key')
    expect(qiandao.text()).toContain('当前 Key（Windows 用户变量）：共享备用')

    commands.listCliProfiles.mockResolvedValueOnce({
      ...inventory, profiles: [
        { ...inventory.profiles[0], keyStatus: { ...inventory.profiles[0].keyStatus, user: 'set' } },
        { ...inventory.profiles[1], keyStatus: { ...inventory.profiles[1].keyStatus, matchedUserKeyName: '共享主用' } },
      ],
    })
    const refresh = wrapper.findAll('button').find((button) => button.text() === '刷新')
    if (!refresh) throw new Error('找不到刷新按钮')
    await refresh.trigger('click')
    await flushPromises()
    expect(commands.listCliProfiles).toHaveBeenCalledTimes(2)
    expect(agentrouter.text()).toContain('当前 Key（Windows 用户变量）：未能匹配已保存的 Key')
    expect(qiandao.text()).toContain('当前 Key（Windows 用户变量）：共享主用')
    expect(qiandao.text()).not.toContain('共享备用')
    wrapper.unmount()
  })

  it('keeps a new key in the masked field only and clears it on cancel and unmount', async () => {
    const wrapper = mount(CliProfilesView, { attachTo: document.body })
    await flushPromises()
    const opener = wrapper.get<HTMLButtonElement>('[aria-label="设置 agentrouter 的 Key"]')
    opener.element.focus()
    await opener.trigger('click')
    await flushPromises()
    const input = wrapper.get<HTMLInputElement>('[name="profile-new-key"]')
    expect(input.attributes('type')).toBe('password')
    expect(input.element.value).toBe('')
    expect(wrapper.text()).toContain('没有可复用的同供应商 Key')
    expect(wrapper.text()).toContain('不会导入当前 Relay 进程中的值')
    await input.setValue(draft)
    expect(wrapper.text()).not.toContain(draft)
    await wrapper.get('[aria-label="取消编辑 Key"]').trigger('click')
    await flushPromises()
    expect(input.element.value).toBe('')
    expect(commands.saveProfileKey).not.toHaveBeenCalled()

    await opener.trigger('click')
    await flushPromises()
    const reopened = wrapper.get<HTMLInputElement>('[name="profile-new-key"]')
    expect(reopened.element.value).toBe('')
    await reopened.setValue(draft)
    wrapper.unmount()
    expect(reopened.element.value).toBe('')
  })

  it('confirms one scoped save, clears the draft immediately and refreshes persisted status', async () => {
    let completeSave!: (outcome: { windowsNotified: boolean }) => void
    commands.saveProfileKey.mockReturnValue(new Promise((resolve) => { completeSave = resolve }))
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    await wrapper.get('[aria-label="设置 agentrouter 的 Key"]').trigger('click')
    await flushPromises()
    const input = wrapper.get<HTMLInputElement>('[name="profile-new-key"]')
    await input.setValue(draft)
    await wrapper.get('form[aria-label="设置 Profile Key"]').trigger('submit')
    expect(input.element.value).toBe('')
    expect(commands.saveProfileKey).toHaveBeenCalledWith({
      profileName: 'agentrouter', token: 'edit-token', newKey: draft,
    })
    expect(commands.listCliProfiles).toHaveBeenCalledOnce()
    commands.listCliProfiles.mockResolvedValueOnce({
      ...inventory, profiles: [
        { ...inventory.profiles[0], keyStatus: { ...inventory.profiles[0].keyStatus, user: 'set' } },
        inventory.profiles[1],
      ],
    })
    completeSave({ windowsNotified: false })
    await flushPromises()
    expect(commands.listCliProfiles).toHaveBeenCalledTimes(2)
    expect(wrapper.text()).toContain('已保存到 Windows 用户环境变量')
    expect(wrapper.text()).toContain('完全退出终端后重新打开')
    expect(wrapper.find('[aria-label="更换 agentrouter 的 Key"]').exists()).toBe(true)
    expect(writeText).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('shows an unfinished transaction without retaining the key', async () => {
    commands.saveProfileKey.mockRejectedValue(new RelayCommandError(
      'ROLLBACK_INCOMPLETE', '无法确认原用户变量已恢复。',
    ))
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    await wrapper.get('[aria-label="设置 agentrouter 的 Key"]').trigger('click')
    await flushPromises()
    await wrapper.get('[name="profile-new-key"]').setValue(draft)
    commands.listCliProfiles.mockResolvedValueOnce({ ...inventory, pendingWrite: true })
    await wrapper.get('form[aria-label="设置 Profile Key"]').trigger('submit')
    await flushPromises()
    expect(wrapper.text()).toContain('无法确认原用户变量已恢复')
    expect(wrapper.text()).toContain('有一次保存结果未确认')
    expect(wrapper.text()).not.toContain(draft)
    expect(wrapper.text()).not.toContain('已保存到 Windows 用户环境变量')
    wrapper.unmount()
  })

  it('applies a named key in one click by entry ID and refreshes persisted status', async () => {
    commands.prepareProfileKeyEdit.mockResolvedValueOnce({
      ...edit,
      providerKeys: [{ id: 'primary-id', name: '主用' }, { id: 'backup-id', name: '备用' }],
    })
    let completeSave!: (outcome: { windowsNotified: boolean }) => void
    commands.applyProfileProviderKey.mockReturnValue(new Promise((resolve) => { completeSave = resolve }))
    const wrapper = mount(CliProfilesView)
    await flushPromises()
    await wrapper.get('[aria-label="设置 agentrouter 的 Key"]').trigger('click')
    await flushPromises()
    expect(commands.applyProfileProviderKey).not.toHaveBeenCalled()
    const primary = wrapper.get<HTMLButtonElement>('[aria-label="使用已保存的 Key：主用"]')
    const backup = wrapper.get<HTMLButtonElement>('[aria-label="使用已保存的 Key：备用"]')
    const input = wrapper.get<HTMLInputElement>('[name="profile-new-key"]')
    await input.setValue(draft)
    await backup.trigger('click')
    expect(input.element.value).toBe('')
    expect(primary.element.disabled).toBe(true)
    expect(backup.element.disabled).toBe(true)
    await primary.trigger('click')
    expect(commands.applyProfileProviderKey).toHaveBeenCalledExactlyOnceWith({
      profileName: 'agentrouter', token: 'edit-token', apiKeyId: 'backup-id',
    })
    expect(commands.saveProfileKey).not.toHaveBeenCalled()
    expect(writeText).not.toHaveBeenCalled()

    commands.listCliProfiles.mockResolvedValueOnce({
      ...inventory, profiles: [
        { ...inventory.profiles[0], keyStatus: { ...inventory.profiles[0].keyStatus, user: 'set', matchedUserKeyName: '备用' } },
        inventory.profiles[1],
      ],
    })
    completeSave({ windowsNotified: true })
    await flushPromises()
    expect(wrapper.find('[aria-label="更换 agentrouter 的 Key"]').exists()).toBe(true)
    expect(wrapper.text()).toContain('当前 Key（Windows 用户变量）：备用')
    expect(wrapper.text()).toContain('请从已刷新的终端环境重新启动 Codex')
    wrapper.unmount()
  })

  it('未关联 Profile 可手动添加模型并复制带 -m 的命令', async () => {
    commands.listCliProfiles.mockResolvedValue({
      ...inventory,
      profiles: [{ ...inventory.profiles[0], providerId: 'openai', problem: 'unsupportedAuthentication', keyStatus: null }],
    } satisfies CliProfileList)
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const catalog: ConnectionList = {
      profiles: [],
      globalBindings: {},
      cliBindings: {},
      referenceStates: [],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    commands.listConnectionProfiles.mockResolvedValue(catalog)
    commands.updateCliProfileModelOptions.mockRejectedValueOnce(
      new RelayCommandError('INVALID_MODEL_ID', '模型名称格式无效，请检查后重试。'),
    ).mockResolvedValueOnce({
      ...catalog,
      referenceStates: [],
      modelOptions: [{
        target: { kind: 'profile', profileName: 'agentrouter' },
        manualModels: ['manual-model'],
        fetchedModels: [],
        fetchedAt: null,
      } satisfies SavedCliModelOptions],
    }).mockResolvedValueOnce(catalog)
    const wrapper = mount(CliProfilesView, { attachTo: document.body })
    await flushPromises()

    await wrapper.get('[aria-label="管理 agentrouter 的模型候选"]').trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('尚无候选模型')
    expect(document.body.querySelector('[aria-label="获取模型列表"]')).toBeNull()
    const dialog = wrapper.getComponent(CliProfileModelDialog)
    await dialog.get('[aria-label="手动模型 ID"]').setValue('rejected-model')
    await dialog.get('form').trigger('submit')
    await flushPromises()
    const copyButton = dialog.get<HTMLButtonElement>('[aria-label="复制带模型的启动命令"]')
    expect(copyButton.element.disabled).toBe(true)
    expect(dialog.text()).not.toContain(' -m rejected-model')
    await wrapper.getComponent(CliProfileModelDialog).get('[aria-label="手动模型 ID"]').setValue('manual-model')
    await wrapper.getComponent(CliProfileModelDialog).findAll('button').find((button) => button.text() === '添加模型')!.trigger('click')
    await flushPromises()
    expect(commands.updateCliProfileModelOptions).toHaveBeenCalledWith({
      profileName: 'agentrouter',
      modelId: 'manual-model',
      action: 'add',
      expectedFiles: catalog.fingerprints,
    })
    await wrapper.getComponent(CliProfileModelDialog).get('[aria-label="选择模型 manual-model"]').trigger('click')
    await wrapper.getComponent(CliProfileModelDialog).get('[aria-label="复制带模型的启动命令"]').trigger('click')
    await flushPromises()
    expect(writeText).toHaveBeenLastCalledWith('codex -p agentrouter -m manual-model')
    expect(commands.fetchCliProfileModels).not.toHaveBeenCalled()
    await wrapper.getComponent(CliProfileModelDialog).get('[aria-label="移除手动模型 manual-model"]').trigger('click')
    await flushPromises()
    expect(commands.updateCliProfileModelOptions).toHaveBeenLastCalledWith({
      profileName: 'agentrouter',
      modelId: 'manual-model',
      action: 'remove',
      expectedFiles: catalog.fingerprints,
    })
    expect(copyButton.element.disabled).toBe(true)
    expect(dialog.text()).not.toContain(' -m manual-model')
    wrapper.unmount()
  })

  describe('继承的同名模型', () => {
    const model = 'gpt-6.3-astra'
    const binding = { connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary' }
    const target = { kind: 'connectionKey', ...binding } as const
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const catalog: ConnectionList = {
      profiles: [{
        id: 'connection', name: '共享档案', revision: 1,
        baseUrls: [{ id: 'url', name: '主地址', url: 'https://shared.example.test/v1' }],
        apiKeys: [{ id: 'primary', name: '主用' }],
      }],
      globalBindings: {},
      cliBindings: { agentrouter: binding, qiandao: binding },
      referenceStates: [],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    const selectModel = `[aria-label="选择模型 ${model}"]`
    const applyModel = `[aria-label="将模型 ${model} 应用到 agentrouter 配置"]`

    it('已获取的继承模型可应用、复制或另存为手动项，共享候选按各自的模型来源过滤', async () => {
      const options = { target, manualModels: [], fetchedModels: [model] }
      commands.listConnectionProfiles.mockResolvedValue({ ...catalog, modelOptions: [options] })
      commands.updateCliProfileModelOptions.mockResolvedValue({
        ...catalog, modelOptions: [{ ...options, manualModels: [model] }],
      })
      commands.listCliProfiles.mockResolvedValue({
        ...inventory,
        profiles: [
          { ...inventory.profiles[0], model, modelSource: 'default', reasoningEffort: 'max', reasoningEffortSource: 'default' },
          { ...inventory.profiles[1], model, modelSource: 'default', reasoningEffort: 'max', reasoningEffortSource: 'default' },
        ],
      } satisfies CliProfileList)
      const wrapper = mount(CliProfilesView, { attachTo: document.body })
      await flushPromises()
      await wrapper.get('[aria-label="管理 agentrouter 的模型候选"]').trigger('click')
      await flushPromises()
      const dialog = wrapper.getComponent(CliProfileModelDialog)
      expect(dialog.get('.default-model-row').text()).toContain('继承默认配置')
      expect(dialog.text()).toContain('等级继承默认配置')
      expect(dialog.find(applyModel).exists()).toBe(true)
      await dialog.get(selectModel).trigger('click')
      await dialog.get('[aria-label="复制带模型的启动命令"]').trigger('click')
      expect(writeText).toHaveBeenCalledWith(`codex -p agentrouter -m ${model}`)
      await dialog.get('[aria-label="手动模型 ID"]').setValue(model)
      await dialog.get('form').trigger('submit')
      await flushPromises()
      expect(commands.updateCliProfileModelOptions).toHaveBeenCalledWith({
        profileName: 'agentrouter', modelId: model, action: 'add', expectedFiles: catalog.fingerprints,
      })
      expect(dialog.findAll(selectModel)).toHaveLength(1)
      expect(dialog.get(selectModel).text()).toContain('获取')
      expect(dialog.get(selectModel).text()).toContain('手动')
      expect(dialog.get('.default-model-row').text()).toContain('继承默认配置')
      expect(dialog.text()).toContain('等级继承默认配置')
      expect(commands.applyCliProfileModel).not.toHaveBeenCalled()
      expect(commands.applyCliProfileReasoningEffort).not.toHaveBeenCalled()

      await dialog.findAll('button').find((button) => button.text() === '关闭')!.trigger('click')
      await wrapper.get('[aria-label="管理 qiandao 的模型候选"]').trigger('click')
      await flushPromises()
      expect(dialog.props('profileName')).toBe('qiandao')
      expect(dialog.find(selectModel).exists()).toBe(true)
      wrapper.unmount()
    })

    it('只过滤当前 Profile 显式设置的模型，不从其他继承 Profile 的共享候选中隐藏它', async () => {
      commands.listConnectionProfiles.mockResolvedValue({
        ...catalog,
        modelOptions: [{ target, manualModels: [], fetchedModels: [model] }],
      })
      commands.listCliProfiles.mockResolvedValue({
        ...inventory,
        profiles: [
          { ...inventory.profiles[0], model, modelSource: 'default' },
          { ...inventory.profiles[1], model, modelSource: 'profile' },
        ],
      } satisfies CliProfileList)

      const wrapper = mount(CliProfilesView, { attachTo: document.body })
      await flushPromises()
      await wrapper.get('[aria-label="管理 qiandao 的模型候选"]').trigger('click')
      await flushPromises()
      const dialog = wrapper.getComponent(CliProfileModelDialog)
      expect(dialog.props('modelSource')).toBe('profile')
      expect(dialog.find(selectModel).exists()).toBe(false)
      await dialog.findAll('button').find((button) => button.text() === '关闭')!.trigger('click')
      await wrapper.get('[aria-label="管理 agentrouter 的模型候选"]').trigger('click')
      await flushPromises()
      expect(dialog.props('modelSource')).toBe('default')
      expect(dialog.find(selectModel).exists()).toBe(true)
      wrapper.unmount()
    })

    it.each(['手动添加', '已获取'])('%s的继承模型可重试应用，同名固定后仍继承等级', async (source) => {
      const manual = source === '手动添加'
      const options = { target, manualModels: manual ? [model] : [], fetchedModels: manual ? [] : [model] }
      const linkedCatalog: ConnectionList = {
        ...catalog, modelOptions: [options],
        fingerprints: { ...catalog.fingerprints, preferences: { ...missing, exists: true, len: 128 } },
      }
      const inheritedProfile = {
        ...inventory.profiles[1], name: 'agentrouter', command: 'codex -p agentrouter',
        model, modelSource: 'default' as const,
        reasoningEffort: 'max', reasoningEffortSource: 'default' as const,
        reasoningEffortOptions: ['low', 'medium', 'high', 'xhigh', 'max'],
      }
      const inheritedInventory: CliProfileList = { ...inventory, profiles: [inheritedProfile] }
      const appliedInventory: CliProfileList = {
        ...inheritedInventory,
        profiles: [{ ...inheritedProfile, modelSource: 'profile' }],
      }
      commands.listConnectionProfiles.mockResolvedValue(manual ? catalog : linkedCatalog)
      if (manual) commands.updateCliProfileModelOptions.mockResolvedValueOnce(linkedCatalog)
      commands.listCliProfiles
        .mockResolvedValueOnce(inheritedInventory)
        .mockResolvedValueOnce(appliedInventory)
      commands.applyCliProfileModel
        .mockRejectedValueOnce(new RelayCommandError('EXTERNAL_MODIFICATION_CONFLICT', '配置已变化，请刷新后重试。'))
        .mockResolvedValueOnce(linkedCatalog)

      const wrapper = mount(CliProfilesView, { attachTo: document.body })
      await flushPromises()
      await wrapper.get('[aria-label="管理 agentrouter 的模型候选"]').trigger('click')
      await flushPromises()
      const dialog = wrapper.getComponent(CliProfileModelDialog)
      if (manual) {
        expect(dialog.find(selectModel).exists()).toBe(false)
        const input = dialog.get('[aria-label="手动模型 ID"]')
        await input.setValue(model)
        await dialog.get('form').trigger('submit')
        await flushPromises()
        expect(dialog.get(selectModel).text()).toContain('手动')
        expect(dialog.get('.default-model-row').text()).toContain('继承默认配置')
        expect(dialog.text()).toContain('等级继承默认配置')
        await input.setValue(model)
        await dialog.get('form').trigger('submit')
        expect(dialog.text()).toContain('该模型已是手动候选。')
        expect(commands.updateCliProfileModelOptions).toHaveBeenCalledTimes(1)
        expect(commands.applyCliProfileModel).not.toHaveBeenCalled()
        await input.setValue('')
      }
      await dialog.get(selectModel).trigger('click')
      const copy = dialog.get<HTMLButtonElement>('[aria-label="复制带模型的启动命令"]')
      await copy.trigger('click')
      await flushPromises()
      expect(copy.text()).toContain('已复制')

      await dialog.get(applyModel).trigger('click')
      await flushPromises()
      expect(dialog.text()).toContain('配置已变化，请刷新后重试。')
      expect(dialog.get('.default-model-row').text()).toContain('继承默认配置')
      expect(dialog.text()).toContain('等级继承默认配置')
      expect(dialog.find(selectModel).exists()).toBe(true)
      expect(dialog.text()).toContain(' -m ' + model)
      expect(copy.text()).toContain('已复制')
      expect(commands.applyCliProfileModel).toHaveBeenLastCalledWith({
        profileName: 'agentrouter', modelId: model, expectedFiles: linkedCatalog.fingerprints,
      })

      await dialog.get(applyModel).trigger('click')
      await flushPromises()
      expect(commands.listCliProfiles).toHaveBeenCalledTimes(2)
      expect(dialog.props('currentModel')).toBe(model)
      expect(dialog.props('modelSource')).toBe('profile')
      expect(dialog.get('.default-model-row').text()).not.toContain('继承默认配置')
      expect(dialog.text()).toContain(`${model} (max)`)
      expect(dialog.text()).toContain('等级继承默认配置')
      expect(dialog.find(selectModel).exists()).toBe(false)
      expect(dialog.text()).not.toContain(' -m ' + model)
      expect(copy.element.disabled).toBe(true)
      expect(copy.text()).toContain('复制命令')
      const card = wrapper.get('[aria-label="CLI Profile agentrouter"]')
      expect(card.text()).toContain(`当前模型：${model} (max)`)
      expect(card.text()).not.toContain('模型继承默认配置')
      expect(card.text()).toContain('等级继承默认配置')
      expect(commands.applyCliProfileReasoningEffort).not.toHaveBeenCalled()
      wrapper.unmount()
    })
  })

  it('已关联 Profile 仅在用户触发时获取模型，并只提交代理选择和文件基线', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const catalog: ConnectionList = {
      profiles: [{
        id: 'connection', name: '共享档案', revision: 1,
        baseUrls: [{ id: 'url', name: '主地址', url: 'https://vendor.example.test/v1' }],
        apiKeys: [{ id: 'primary', name: '主用' }],
      }],
      globalBindings: {},
      cliBindings: { agentrouter: { connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary', authMode: 'bearerToken' } },
      referenceStates: [],
      modelOptions: [{
        target: { kind: 'connectionKey', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary' },
        manualModels: ['cached-manual'],
        fetchedModels: ['cached-fetched', inventory.profiles[0].model],
        fetchedAt: '2026-12-10T00:00:00Z',
      }],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    commands.listConnectionProfiles.mockResolvedValue(catalog)
    commands.fetchCliProfileModels
      .mockRejectedValueOnce(new RelayCommandError('MODEL_LIST_TIMEOUT', '获取模型列表超时，请稍后重试或手动添加模型。'))
      .mockResolvedValue({
      ...catalog,
      referenceStates: [],
      modelOptions: [{
        target: { kind: 'connectionKey', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary' },
        manualModels: ['cached-manual'],
        fetchedModels: ['fetched-model'],
        fetchedAt: '2026-12-11T00:00:00Z',
      }],
    })
    const wrapper = mount(CliProfilesView, {
      attachTo: document.body,
      props: { networkProxyEnabled: true },
    })
    await flushPromises()
    await wrapper.get('[aria-label="管理 agentrouter 的模型候选"]').trigger('click')
    await flushPromises()
    const dialog = wrapper.getComponent(CliProfileModelDialog)
    expect(commands.fetchCliProfileModels).not.toHaveBeenCalled()
    expect(dialog.find(`[aria-label="选择模型 ${inventory.profiles[0].model}"]`).exists()).toBe(false)
    expect(dialog.text()).toContain('cached-manual')
    expect(dialog.text()).toContain('cached-fetched')
    dialog.getComponent(ElCheckbox).vm.$emit('update:modelValue', true)
    await flushPromises()
    await dialog.get('[aria-label="获取模型列表"]').trigger('click')
    await flushPromises()
    expect(dialog.text()).toContain('获取模型列表超时')
    expect(dialog.text()).toContain('cached-manual')
    expect(dialog.text()).toContain('cached-fetched')
    await dialog.get('[aria-label="获取模型列表"]').trigger('click')
    await flushPromises()
    expect(commands.fetchCliProfileModels).toHaveBeenLastCalledWith({
      profileName: 'agentrouter',
      useProxy: true,
      expectedFiles: catalog.fingerprints,
    })
    expect(dialog.text()).toContain('fetched-model')
    expect(dialog.text()).toContain('cached-manual')
    wrapper.unmount()
  })

  it('支持通过预选档案自动打开批量新建弹窗、提交创建以及二次确认删除 Profile', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const connectionCatalog: ConnectionList = {
      profiles: [{
        id: 'conn-parallel',
        name: 'ParallelVendor',
        revision: 1,
        baseUrls: [{ id: 'url-1', name: '主地址', url: 'https://parallel.example.test/v1' }],
        apiKeys: [
          { id: 'k-1', name: 'KeyA' },
          { id: 'k-2', name: 'KeyB' },
        ],
      }],
      globalBindings: {},
      cliBindings: {},
      referenceStates: [],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    commands.listConnectionProfiles.mockResolvedValue(connectionCatalog)
    commands.createCliProfiles.mockResolvedValue({
      ...connectionCatalog,
      cliBindings: {
        'parallelvendor-keya': { connectionId: 'conn-parallel', baseUrlId: 'url-1', apiKeyId: 'k-1', authMode: 'bearerToken' },
        'parallelvendor-keyb': { connectionId: 'conn-parallel', baseUrlId: 'url-1', apiKeyId: 'k-2', authMode: 'bearerToken' },
      },
    })
    commands.deleteCliProfile.mockResolvedValue(connectionCatalog)

    const wrapper = mount(CliProfilesView, {
      props: { initialCreateConnectionId: 'conn-parallel' },
    })
    await flushPromises()

    expect(wrapper.emitted('consumedCreateConnection')).toHaveLength(1)
    expect(wrapper.text()).toContain('从连接档案批量新建 CLI Profiles')
    await wrapper.get('form.create-form').trigger('submit')
    await flushPromises()

    expect(commands.createCliProfiles).toHaveBeenCalledWith({
      connectionId: 'conn-parallel',
      baseUrlId: 'url-1',
      entries: [
        { profileName: 'parallelvendor-keya', apiKeyId: 'k-1', authMode: 'bearerToken', overwriteExisting: false },
        { profileName: 'parallelvendor-keyb', apiKeyId: 'k-2', authMode: 'bearerToken', overwriteExisting: false },
      ],
      expectedFiles: connectionCatalog.fingerprints,
    })
    expect(wrapper.text()).toContain('已创建 2 个 CLI Profile')

    // 二次确认删除已有 Profile
    await wrapper.get('[aria-label="删除 Profile agentrouter"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('确认删除 Profile「agentrouter」')
    await wrapper.findAll('button').find((btn) => btn.text() === '确认删除')!.trigger('click')
    await flushPromises()

    expect(commands.deleteCliProfile).toHaveBeenCalledWith('agentrouter', connectionCatalog.fingerprints)
    expect(wrapper.text()).toContain('已删除 Profile「agentrouter」')
    wrapper.unmount()
  })

  it('CLI Profiles 工作区仅保留 Profile 管理入口', async () => {
    for (const profiles of [inventory.profiles, []]) {
      commands.listCliProfiles.mockResolvedValueOnce({ ...inventory, profiles })
      const wrapper = mount(CliProfilesView)
      await flushPromises()
      expect(wrapper.text()).not.toContain('模型发现与批量分组')
      expect(wrapper.text()).toContain('新建 CLI Profiles')
      if (!profiles.length) expect(wrapper.text()).toContain('从连接档案批量新建 Profile')
      wrapper.unmount()
    }
  })

  it('支持按名称或模型轻量筛选 CLI Profiles，并可一键清空恢复', async () => {
    const wrapper = mount(CliProfilesView)
    await flushPromises()

    const filterInput = wrapper.get('[aria-label="筛选 CLI Profiles"]')
    await filterInput.setValue('qiandao')
    expect(wrapper.findAll('article[aria-label^="CLI Profile "]')).toHaveLength(1)
    expect(wrapper.find('article[aria-label="CLI Profile qiandao"]').exists()).toBe(true)

    await filterInput.setValue('no-match-profile')
    expect(wrapper.findAll('article[aria-label^="CLI Profile "]')).toHaveLength(0)
    expect(wrapper.text()).toContain('没有匹配的 CLI Profile')

    await wrapper.get('[aria-label="清空 CLI Profile 筛选"]').trigger('click')
    expect(wrapper.findAll('article[aria-label^="CLI Profile "]')).toHaveLength(2)
    wrapper.unmount()
  })

  it('支持在卡片中点击用记事本打开配置文件，并在打开失败时展示安全错误', async () => {
    const wrapper = mount(CliProfilesView)
    await flushPromises()

    await wrapper.get('[aria-label="使用记事本打开 agentrouter 的配置文件"]').trigger('click')
    await flushPromises()
    expect(commands.openCliProfileFile).toHaveBeenCalledWith('agentrouter')

    commands.openCliProfileFile.mockRejectedValueOnce(
      new RelayCommandError('OPEN_CLI_PROFILE_FILE_FAILED', '无法使用记事本打开 CLI Profile 配置文件。'),
    )
    await wrapper.get('[aria-label="使用记事本打开 qiandao 的配置文件"]').trigger('click')
    await flushPromises()
    expect(commands.openCliProfileFile).toHaveBeenLastCalledWith('qiandao')
    expect(wrapper.text()).toContain('无法使用记事本打开 CLI Profile 配置文件。')
    wrapper.unmount()
  })

  it('在模型命令弹窗获取模型后支持一键应用到当前 Profile 配置文件并刷新默认模型', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const catalog: ConnectionList = {
      profiles: [{
        id: 'connection',
        name: '共享档案',
        revision: 1,
        baseUrls: [{ id: 'url', name: '主地址', url: 'https://shared.example.test/v1' }],
        apiKeys: [{ id: 'primary', name: '主用' }],
      }],
      globalBindings: {},
      cliBindings: {
        agentrouter: { connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary', authMode: 'bearerToken' },
      },
      referenceStates: [],
      modelOptions: [],
      fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    const fetchedCatalog: ConnectionList = {
      ...catalog,
      modelOptions: [{
        target: { kind: 'connectionKey', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'primary' },
        manualModels: [],
        fetchedModels: ['gpt-6.3-astra', 'gpt-6.2-sol'],
        fetchedAt: '2026-12-13T00:00:00Z',
      }],
    }
    commands.listConnectionProfiles.mockResolvedValue(catalog)
    commands.fetchCliProfileModels.mockResolvedValueOnce(fetchedCatalog)
    commands.applyCliProfileModel.mockResolvedValueOnce(fetchedCatalog)
    commands.listCliProfiles
      .mockResolvedValueOnce(inventory)
      .mockResolvedValueOnce({
        ...inventory,
        profiles: [
          { ...inventory.profiles[0], model: 'gpt-6.3-astra', modelSource: 'profile' },
          inventory.profiles[1],
        ],
      })

    const wrapper = mount(CliProfilesView, { attachTo: document.body })
    await flushPromises()

    await wrapper.get('[aria-label="管理 agentrouter 的模型候选"]').trigger('click')
    await flushPromises()
    const dialog = wrapper.getComponent(CliProfileModelDialog)
    await dialog.get('[aria-label="获取模型列表"]').trigger('click')
    await flushPromises()

    await dialog.get('[aria-label="将模型 gpt-6.3-astra 应用到 agentrouter 配置"]').trigger('click')
    await flushPromises()

    expect(commands.applyCliProfileModel).toHaveBeenCalledWith({
      profileName: 'agentrouter',
      modelId: 'gpt-6.3-astra',
      expectedFiles: fetchedCatalog.fingerprints,
    })
    expect(dialog.text()).toContain('已将默认模型「gpt-6.3-astra」应用到 Profile「agentrouter」')
    expect(dialog.props('currentModel')).toBe('gpt-6.3-astra')
    expect(dialog.props('modelSource')).toBe('profile')
    expect(dialog.props('reasoningEffortSource')).toBe('profile')
    expect(wrapper.get('[aria-label="CLI Profile agentrouter"]').text()).toContain('当前模型：gpt-6.3-astra (high)')
    wrapper.unmount()
  })

  it('支持组内 Profile 键盘与拖拽排序、失败回滚，并在筛选时禁用排序', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const fingerprints = { config: missing, auth: missing, providers: missing, preferences: missing }
    const orderedInventory: CliProfileList = {
      ...inventory,
      groupOrder: [],
      fingerprints,
    }
    const reorderedInventory: CliProfileList = {
      ...orderedInventory,
      profiles: [inventory.profiles[1], inventory.profiles[0]],
    }
    commands.listCliProfiles.mockResolvedValue(orderedInventory)
    commands.listConnectionProfiles.mockResolvedValue({
      profiles: [],
      globalBindings: {},
      cliBindings: {},
      modelOptions: [],
      referenceStates: [],
      fingerprints,
    })
    commands.reorderCliProfiles
      .mockResolvedValueOnce(reorderedInventory)
      .mockRejectedValueOnce(new RelayCommandError('EXTERNAL_MODIFICATION_CONFLICT', '配置已外部变化，请刷新。'))

    const wrapper = mount(CliProfilesView, { attachTo: document.body })
    await flushPromises()

    const cardNames = () =>
      wrapper.findAll('[data-profile-name]').map((node) => node.attributes('data-profile-name'))
    expect(cardNames()).toEqual(['agentrouter', 'qiandao'])

    // 键盘向下移动第一位 Profile
    await wrapper.get('[aria-label="拖动 agentrouter 排序"]').trigger('keydown', { key: 'ArrowDown' })
    await flushPromises()

    expect(commands.reorderCliProfiles).toHaveBeenCalledWith({
      profileNames: ['qiandao', 'agentrouter'],
      expectedFiles: fingerprints,
    })
    expect(cardNames()).toEqual(['qiandao', 'agentrouter'])
    expect(wrapper.text()).toContain('CLI Profiles 顺序已保存。')

    // 拖拽失败时自动回滚并提示错误
    const handle = wrapper.get('[aria-label="拖动 qiandao 排序"]')
    const targetItem = wrapper.get('[data-profile-name="agentrouter"]').element.parentElement!
    await handle.trigger('dragstart')
    targetItem.dispatchEvent(new Event('dragover', { bubbles: true, cancelable: true }))
    targetItem.dispatchEvent(new Event('drop', { bubbles: true, cancelable: true }))
    await flushPromises()

    expect(cardNames()).toEqual(['qiandao', 'agentrouter'])
    expect(wrapper.text()).toContain('配置已外部变化，请刷新。')

    // 筛选期间禁用排序并显示提示，清空筛选后恢复
    await wrapper.get('[aria-label="筛选 CLI Profiles"]').setValue('qiandao')
    await flushPromises()
    expect(wrapper.text()).not.toContain('agentrouter')

    await wrapper.get('[aria-label="筛选 CLI Profiles"]').setValue('example.test')
    await flushPromises()
    expect(wrapper.text()).toContain('清空筛选后可拖动左侧手柄或聚焦后按 ↑/↓ 调整顺序')
    expect(wrapper.get('[aria-label="拖动 qiandao 排序"]').attributes('disabled')).toBeDefined()

    await wrapper.get('[aria-label="筛选 CLI Profiles"]').setValue('')
    await flushPromises()
    expect(wrapper.get('[aria-label="拖动 qiandao 排序"]').attributes('disabled')).toBeUndefined()
    wrapper.unmount()
  })

  it('支持分组顺序排序与跨组隔离拖拽，且按持久化 groupOrder 渲染分组', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const fingerprints = { config: missing, auth: missing, providers: missing, preferences: missing }
    const multiInventory: CliProfileList = {
      ...inventory,
      groupOrder: [],
      fingerprints,
    }
    const catalog: ConnectionList = {
      profiles: [{
        id: 'conn-a',
        name: '共享档案 A',
        revision: 1,
        baseUrls: [{ id: 'url', name: '主地址', url: 'https://shared.example.test/v1' }],
        apiKeys: [{ id: 'primary', name: '主用' }],
      }],
      globalBindings: {},
      cliBindings: {
        agentrouter: { connectionId: 'conn-a', baseUrlId: 'url', apiKeyId: 'primary', authMode: 'bearerToken' },
      },
      referenceStates: [],
      modelOptions: [],
      fingerprints,
    }
    commands.listCliProfiles.mockResolvedValue(multiInventory)
    commands.listConnectionProfiles.mockResolvedValue(catalog)
    commands.reorderCliProfiles.mockResolvedValueOnce({
      ...multiInventory,
      groupOrder: ['unlinked', 'connection:conn-a'],
    })

    const wrapper = mount(CliProfilesView, { attachTo: document.body })
    await flushPromises()

    const groupIds = () =>
      wrapper.findAll('[data-group-id]').map((node) => node.attributes('data-group-id'))
    expect(groupIds()).toEqual(['connection:conn-a', 'unlinked'])

    await wrapper.get('[aria-label="拖动分组 共享档案 A 排序"]').trigger('keydown', { key: 'ArrowDown' })
    await flushPromises()

    expect(commands.reorderCliProfiles).toHaveBeenCalledWith({
      groupOrder: ['unlinked', 'connection:conn-a'],
      expectedFiles: fingerprints,
    })
    expect(groupIds()).toEqual(['unlinked', 'connection:conn-a'])
    expect(wrapper.text()).toContain('CLI Profile 分组顺序已保存。')
    wrapper.unmount()
  })

  it('在模型后括号显示当前等级，并支持从卡片和模型对话框更改或恢复继承默认等级', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const fingerprints = { config: missing, auth: missing, providers: missing, preferences: missing }
    const catalog: ConnectionList = {
      profiles: [],
      globalBindings: {},
      cliBindings: {},
      referenceStates: [],
      modelOptions: [],
      fingerprints,
    }
    commands.listConnectionProfiles.mockResolvedValue(catalog)
    commands.applyCliProfileReasoningEffort.mockResolvedValue(catalog)
    commands.listCliProfiles
      .mockResolvedValueOnce(inventory)
      .mockResolvedValueOnce({
        ...inventory,
        profiles: [
          { ...inventory.profiles[0], reasoningEffort: 'xhigh', reasoningEffortSource: 'profile' },
          inventory.profiles[1],
        ],
      })
      .mockResolvedValueOnce({
        ...inventory,
        profiles: [
          { ...inventory.profiles[0], reasoningEffort: 'medium', reasoningEffortSource: 'default' },
          inventory.profiles[1],
        ],
      })
      .mockResolvedValueOnce({
        ...inventory,
        profiles: [
          { ...inventory.profiles[0], reasoningEffort: 'max', reasoningEffortSource: 'profile' },
          inventory.profiles[1],
        ],
      })

    const wrapper = mount(CliProfilesView, { attachTo: document.body })
    await flushPromises()

    const firstCard = wrapper.get('[aria-label="CLI Profile agentrouter"]')
    const secondCard = wrapper.get('[aria-label="CLI Profile qiandao"]')
    expect(firstCard.text()).toContain('当前模型：regional-custom-model (high)')
    expect(secondCard.text()).toContain('当前模型：global-default-model (medium)')
    expect(secondCard.text()).toContain('等级继承默认配置')

    // 1. 卡片内下拉直接更改等级
    const effortSelect = wrapper.findAllComponents(ElSelect).find(
      (select) => select.props('ariaLabel') === '更改 agentrouter 的当前等级',
    )!
    effortSelect.vm.$emit('change', 'xhigh')
    await flushPromises()
    expect(commands.applyCliProfileReasoningEffort).toHaveBeenNthCalledWith(1, {
      profileName: 'agentrouter',
      reasoningEffort: 'xhigh',
      expectedFiles: fingerprints,
    })
    expect(wrapper.get('[aria-label="CLI Profile agentrouter"]').text()).toContain('当前模型：regional-custom-model (xhigh)')
    expect(wrapper.text()).toContain('已将「agentrouter」的当前等级更改为「xhigh」')

    // 2. 卡片内选择恢复继承默认
    effortSelect.vm.$emit('change', '__inherit__')
    await flushPromises()
    expect(commands.applyCliProfileReasoningEffort).toHaveBeenNthCalledWith(2, {
      profileName: 'agentrouter',
      reasoningEffort: null,
      expectedFiles: fingerprints,
    })
    expect(wrapper.get('[aria-label="CLI Profile agentrouter"]').text()).toContain('当前模型：regional-custom-model (medium)')
    expect(wrapper.text()).toContain('已清除「agentrouter」的独立等级设置')

    // 3. 在模型对话框内切换等级
    await wrapper.get('[aria-label="管理 agentrouter 的模型候选"]').trigger('click')
    await flushPromises()
    const dialog = wrapper.getComponent(CliProfileModelDialog)
    expect(dialog.text()).toContain('regional-custom-model (medium)')
    dialog.vm.$emit('applyEffort', 'max')
    await flushPromises()
    expect(commands.applyCliProfileReasoningEffort).toHaveBeenNthCalledWith(3, {
      profileName: 'agentrouter',
      reasoningEffort: 'max',
      expectedFiles: fingerprints,
    })
    expect(dialog.props('currentReasoningEffort')).toBe('max')
    expect(dialog.text()).toContain('已将「agentrouter」的当前等级更改为「max」')
    wrapper.unmount()
  })
})
