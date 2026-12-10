import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ElSelect } from 'element-plus'
import ConnectionBindingPanel from '../components/connections/ConnectionBindingPanel.vue'
import { RelayCommandError } from '../services/tauri'
import type { CliProfileList } from '../types/cliProfile'
import type { ConnectionList } from '../types/connection'
import CliProfilesView from './CliProfilesView.vue'

const commands = vi.hoisted(() => ({
  listCliProfiles: vi.fn(),
  prepareProfileKeyEdit: vi.fn(),
  keepProfileKey: vi.fn(),
  saveProfileKey: vi.fn(),
  applyProfileProviderKey: vi.fn(),
  openProfileEnvironmentSettings: vi.fn(),
  listConnectionProfiles: vi.fn(),
  bindCliConnection: vi.fn(),
  createCliProfiles: vi.fn(),
  deleteCliProfile: vi.fn(),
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
      name: 'agentrouter', command: 'codex -p agentrouter', providerId: 'regional-route',
      host: 'regional.example.test', variable: 'REGIONAL_API_KEY', inheritsDefault: false,
      problem: null, keyStatus: { authMode: 'envKey', presence: 'notDetected', matchedKeyName: null, inherited: false, shadowedToken: false, user: 'notDetected', relayProcess: 'set', matchedUserKeyName: null, restriction: null, sharedWith: [] },
    },
    {
      name: 'qiandao', command: 'codex -p qiandao', providerId: 'shared-route',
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
    commands.listConnectionProfiles.mockResolvedValue({ profiles: [], globalBindings: {}, cliBindings: {}, fingerprints: {} })
    commands.onProvidersChanged.mockResolvedValue(() => {})
    writeText.mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { clipboard: { writeText } })
  })

  afterEach(() => vi.unstubAllGlobals())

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
    await panel.get('[aria-label="修改 agentrouter 的连接档案"]').trigger('click')
    await flushPromises()
    const mode = panel.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === '选择关联认证方式')!
    expect(mode.props('modelValue')).toBe('bearerToken')
    expect(panel.text()).toContain('Token 以明文写入当前 Profile')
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
})
