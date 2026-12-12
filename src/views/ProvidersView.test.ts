import { flushPromises, mount } from '@vue/test-utils'
import { nextTick, ref, shallowRef } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ProviderProfile } from '../types/provider'
import type { ProviderAvailabilityResult, ProviderTestKind } from '../types/providerAvailability'
import { ElDialog } from 'element-plus'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ProviderApiKeyManagerDialog from '../components/ProviderApiKeyManagerDialog.vue'
import ProviderAvailabilityPanel from '../components/ProviderAvailabilityPanel.vue'
import ProviderBaseUrlManagerDialog from '../components/ProviderBaseUrlManagerDialog.vue'
import ProviderCredentialControls from '../components/ProviderCredentialControls.vue'
import ProviderEditor from '../components/ProviderEditor.vue'
import ProviderEndpointControls from '../components/ProviderEndpointControls.vue'
import ProviderPreferenceControls from '../components/ProviderPreferenceControls.vue'
import ProvidersView from './ProvidersView.vue'

const mockUseProviders = vi.hoisted(() => vi.fn())
vi.mock('../composables/useProviders', () => ({ useProviders: mockUseProviders }))
const mockUseProviderAvailability = vi.hoisted(() => vi.fn())
vi.mock('../composables/useProviderAvailability', () => ({
  useProviderAvailability: mockUseProviderAvailability,
}))
const mockUseProviderApiKeyManager = vi.hoisted(() => vi.fn())
vi.mock('../composables/useProviderApiKeyManager', () => ({
  useProviderApiKeyManager: mockUseProviderApiKeyManager,
}))

const fingerprints = {
  config: { exists: true, len: 1, modifiedUnixMillis: 1, sha256: 'config' },
  auth: { exists: true, len: 1, modifiedUnixMillis: 1, sha256: 'auth' },
  providers: { exists: true, len: 1, modifiedUnixMillis: 1, sha256: 'providers' },
  preferences: { exists: true, len: 1, modifiedUnixMillis: 1, sha256: 'preferences' },
}

const modelCatalog = [
  { id: 'gpt-5.6-sol', reasoningEfforts: ['none', 'low', 'medium', 'high', 'xhigh', 'max'], defaultReasoningEffort: 'medium', supportsFast: true },
  { id: 'gpt-5.4-mini', reasoningEfforts: ['none', 'low', 'medium', 'high', 'xhigh'], defaultReasoningEffort: 'none', supportsFast: false },
] as const

function provider(overrides: Partial<ProviderProfile> = {}): ProviderProfile {
  return {
    id: 'provider-a',
    name: 'Provider A',
    baseUrl: 'https://provider-a.example.test/v1',
    baseUrls: [
      {
        id: 'url-primary',
        name: '主用地址',
        url: 'https://provider-a.example.test/v1',
      },
      {
        id: 'url-backup',
        name: '备用地址',
        url: 'https://backup.example.test/v1',
      },
    ],
    selectedBaseUrlId: 'url-primary',
    baseUrlStatus: 'managed',
    apiKeys: [
      { id: 'key-primary', name: '主用密钥' },
      { id: 'key-backup', name: '备用密钥' },
    ],
    selectedApiKeyId: 'key-primary',
    apiKeyStatus: 'managed',
    wireApi: 'responses',
    models: ['gpt-5.6-sol'],
    selectedModel: 'gpt-5.6-sol',
    reasoningEfforts: { 'gpt-5.6-sol': 'medium' },
    fastEnabled: false,
    preferenceConfigured: true,
    apiKeyConfigured: true,
    configurationComplete: true,
    disabledReason: null,
    isActive: false,
    isValid: true,
    validationMessage: null,
    ...overrides,
  }
}

function controller() {
  const providers = ref([provider()])
  const selectedProviderId = shallowRef<string | null>('provider-a')
  const selectedProvider = ref<ProviderProfile | null>(providers.value[0] ?? null)
  const successMessage = shallowRef<string | null>(null)
  const error = shallowRef<{ code: string; message: string } | null>(null)
  const create = vi.fn().mockImplementation(async () => {
    successMessage.value = 'Provider 已保存。'
    return { providers: providers.value, message: successMessage.value }
  })
  const update = vi.fn().mockImplementation(async () => {
    successMessage.value = 'Provider 已更新。'
  })
  const remove = vi.fn().mockImplementation(async () => {
    providers.value = []
    successMessage.value = 'Provider 已删除。'
    return { providers: providers.value, message: successMessage.value }
  })
  const switchTo = vi.fn().mockImplementation(async () => {
    successMessage.value = '已切换到「Provider A」。请重启 Codex 后生效。'
  })
  return {
    providers,
    fingerprints: shallowRef(fingerprints),
    modelCatalog: ref([...modelCatalog]),
    currentAuthImportAvailable: shallowRef(false),
    selectedProviderId,
    selectedProvider,
    activeProvider: ref<ProviderProfile | null>(null),
    loading: shallowRef(false),
    busy: shallowRef(false),
    error,
    successMessage,
    refresh: vi.fn(),
    create,
    reorder: vi.fn(),
    update,
    saveBaseUrls: vi.fn().mockResolvedValue({ providers: [], message: '地址已保存。' }),
    selectBaseUrl: vi.fn().mockResolvedValue({ providers: [], message: '地址已切换。' }),
    selectApiKey: vi.fn().mockResolvedValue({ providers: [], message: '密钥已切换。' }),
    remove,
    switchTo,
    importCurrentKey: vi.fn(),
    updatePreference: vi.fn(),
    updateFast: vi.fn(),
    selectProvider: vi.fn((id: string) => {
      selectedProviderId.value = id
      selectedProvider.value = providers.value.find((item) => item.id === id) ?? null
    }),
  }
}

function apiKeyManagerController() {
  const entries = ref([
    { id: 'key-primary', name: '主用密钥', apiKey: 'test-key-primary-not-real' },
    { id: 'key-backup', name: '备用密钥', apiKey: 'test-key-backup-not-real' },
  ])
  return {
    providerId: shallowRef<string | null>(null),
    entries,
    selectedApiKeyId: shallowRef<string | null>('key-primary'),
    apiKeyStatus: shallowRef<'managed' | 'external' | 'missing' | null>('managed'),
    loading: shallowRef(false),
    busy: shallowRef(false),
    error: shallowRef<{ code: string; message: string } | null>(null),
    successMessage: shallowRef<string | null>(null),
    load: vi.fn().mockResolvedValue(true),
    replaceEntries: vi.fn((next) => {
      entries.value = next
    }),
    save: vi.fn().mockResolvedValue({ providers: [], message: 'API Key 已保存。' }),
    clear: vi.fn(() => {
      entries.value = []
    }),
  }
}

function availabilityController() {
  const results = shallowRef<Record<string, Partial<Record<ProviderTestKind, ProviderAvailabilityResult>>>>({})
  const busy = shallowRef(false)
  const runningKind = shallowRef<ProviderTestKind | null>(null)
  const runningProviderId = shallowRef<string | null>(null)
  const cancelling = shallowRef(false)
  const error = shallowRef<{ code: string; message: string } | null>(null)
  return {
    results,
    busy,
    runningKind,
    runningProviderId,
    cancelling,
    error,
    resultFor: vi.fn((providerId: string, kind: ProviderTestKind) => results.value[providerId]?.[kind] ?? null),
    testApi: vi.fn(),
    testCodex: vi.fn(),
    cancel: vi.fn(),
    invalidateAll: vi.fn(),
  }
}

describe('ProvidersView', () => {
  beforeEach(() => {
    mockUseProviders.mockReset()
    mockUseProviderAvailability.mockReset()
    mockUseProviderApiKeyManager.mockReset()
    mockUseProviderAvailability.mockReturnValue(availabilityController())
    mockUseProviderApiKeyManager.mockReturnValue(apiKeyManagerController())
  })

  it('连接引用定位等待列表加载后选中指定 Provider', async () => {
    const state = controller()
    state.providers.value = []
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView, { props: { initialProviderId: 'provider-b' } })
    expect(state.selectProvider).not.toHaveBeenCalled()
    state.providers.value = [provider(), provider({ id: 'provider-b', name: 'Provider B' })]
    await flushPromises()
    expect(state.selectProvider).toHaveBeenCalledWith('provider-b')
    expect(wrapper.get('[aria-label="所选 Provider 详情"]').text()).toContain('Provider B')
    wrapper.unmount()
  })

  it('引用定位完成后刷新列表保留用户手动选择，再次定位才重新选中', async () => {
    const state = controller()
    state.providers.value = [provider(), provider({ id: 'provider-b', name: 'Provider B' })]
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView, { props: { initialProviderId: 'provider-b' } })
    await flushPromises()
    await wrapper.get('[aria-label="选择 Provider A"]').trigger('click')
    state.providers.value = [...state.providers.value]
    await flushPromises()
    expect(wrapper.get('[aria-label="所选 Provider 详情"]').text()).toContain('Provider A')
    await wrapper.setProps({ initialProviderId: null })
    await wrapper.setProps({ initialProviderId: 'provider-b' })
    await flushPromises()
    expect(wrapper.get('[aria-label="所选 Provider 详情"]').text()).toContain('Provider B')
    wrapper.unmount()
  })

  it('submits create and edit flows through the composable', async () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView)

    await wrapper.get('[aria-label="新增 Provider"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[aria-label="所选 Provider 详情"]').exists()).toBe(true)
    const editor = wrapper.getComponent(ProviderEditor)
    expect(editor.getComponent(ElDialog).props('modelValue')).toBe(true)

    await editor.get('[name="provider-id"]').setValue('provider-b')
    await editor.get('[name="provider-name"]').setValue('Provider B')
    await editor.get('[name="base-url-name"]').setValue('主用地址')
    await editor.get('[name="base-url"]').setValue('https://provider-b.example.test/v1')
    editor.getComponent({ name: 'ElSelect' }).vm.$emit('update:modelValue', ['gpt-5.6-sol'])
    await nextTick()
    await editor.get('[name="api-key-name"]').setValue('主用密钥')
    await editor.get('#provider-api-key').setValue('test-key-provider-not-real')
    await editor.get('form').trigger('submit')
    await flushPromises()
    expect(state.create).toHaveBeenCalledOnce()
    expect(wrapper.emitted('providerCreated')).toHaveLength(1)
    expect(editor.getComponent(ElDialog).props('modelValue')).toBe(false)

    await wrapper.get('[aria-label="编辑 Provider A"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[aria-label="所选 Provider 详情"]').exists()).toBe(true)
    expect(editor.getComponent(ElDialog).props('modelValue')).toBe(true)
    await editor.get('[name="provider-name"]').setValue('Provider A Updated')
    await editor.get('form').trigger('submit')
    await flushPromises()
    expect(state.update).toHaveBeenCalledOnce()
    expect(editor.getComponent(ElDialog).props('modelValue')).toBe(false)
    wrapper.unmount()
  })

  it('keeps the editor dialog open and displays the error inside the dialog on failure', async () => {
    const state = controller()
    state.update.mockImplementationOnce(async () => {
      state.error.value = { code: 'SAVE_FAILED', message: '写入失败，请重试。' }
    })
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView)

    await wrapper.get('[aria-label="编辑 Provider A"]').trigger('click')
    await flushPromises()
    const editor = wrapper.getComponent(ProviderEditor)
    await editor.get('form').trigger('submit')
    await flushPromises()

    expect(editor.getComponent(ElDialog).props('modelValue')).toBe(true)
    expect(editor.get('[role="alert"]').text()).toContain('写入失败，请重试。')
    wrapper.unmount()
  })

  it('opens the create editor when requested by onboarding', async () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)

    const wrapper = mount(ProvidersView, { props: { startCreating: true } })
    await flushPromises()

    const editor = wrapper.getComponent(ProviderEditor)
    expect(editor.getComponent(ElDialog).props('modelValue')).toBe(true)
    expect(editor.find('[name="provider-id"]').exists()).toBe(true)
    wrapper.unmount()
  })

  it('forwards Provider list ordering to the composable', async () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView)

    wrapper.getComponent({ name: 'ProviderList' }).vm.$emit(
      'reorder',
      ['provider-b', 'provider-a'],
    )
    await nextTick()

    expect(state.reorder).toHaveBeenCalledWith(['provider-b', 'provider-a'])
  })

  it('reports onboarding create cancellation without completing setup', async () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView, { props: { startCreating: true } })
    await flushPromises()

    const editor = wrapper.getComponent(ProviderEditor)
    const cancelButton = editor.findAll('button').find((button) => button.text().trim() === '取消')
    expect(cancelButton).toBeDefined()
    await cancelButton?.trigger('click')

    expect(wrapper.emitted('createCancelled')).toHaveLength(1)
    wrapper.unmount()
  })

  it('requires delete confirmation before refreshing the list', async () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView, { attachTo: document.body })

    await wrapper.get('[aria-label="删除 Provider A"]').trigger('click')
    expect(state.remove).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('确认删除')
    expect(wrapper.text()).toContain('config.toml')
    expect(wrapper.text()).toContain('providers.json')
    expect(wrapper.text()).toContain('独立连接档案')

    await wrapper.get('[aria-label="确认操作"]').trigger('click')
    await flushPromises()
    expect(state.remove).toHaveBeenCalledWith('provider-a')
    expect(wrapper.getComponent(ConfirmDialog).props('open')).toBe(false)
  })

  it('keeps a failed deletion in the target dialog instead of another Provider detail pane', async () => {
    const state = controller()
    state.providers.value.push(provider({ id: 'provider-b', name: 'Provider B' }))
    state.remove.mockImplementationOnce(async () => {
      state.error.value = {
        code: 'CONNECTION_ENTRY_IN_USE',
        message: '该 Provider 的连接档案仍被其他入口使用，请先解除关联。',
      }
      return undefined
    })
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView, { attachTo: document.body })

    await wrapper.get('[aria-label="删除 Provider B"]').trigger('click')
    await wrapper.get('[aria-label="确认操作"]').trigger('click')
    await flushPromises()

    const dialog = wrapper.getComponent(ConfirmDialog)
    expect(dialog.props('open')).toBe(true)
    expect(dialog.text()).toContain('Provider B')
    expect(dialog.get('[role="alert"]').text()).toContain('请先解除关联')
    expect(wrapper.get('[aria-label="Provider 详情"]').text()).not.toContain('请先解除关联')
    expect(state.selectedProviderId.value).toBe('provider-a')
    wrapper.unmount()
  })

  it('discards a cancelled delete error and closes the dialog after a successful retry', async () => {
    const state = controller()
    state.providers.value.push(provider({ id: 'provider-b', name: 'Provider B' }))
    state.remove.mockImplementationOnce(async () => {
      state.error.value = { code: 'DELETE_FAILED', message: '删除失败，请重试。' }
      return undefined
    })
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView, { attachTo: document.body })
    await wrapper.get('[aria-label="删除 Provider B"]').trigger('click')
    await wrapper.get('[aria-label="确认操作"]').trigger('click')
    await flushPromises()
    await wrapper.get('[aria-label="取消确认"]').trigger('click')
    await flushPromises()
    expect(wrapper.getComponent(ConfirmDialog).props('open')).toBe(false)
    expect(wrapper.get('[aria-label="Provider 详情"]').text()).not.toContain('删除失败')

    await wrapper.get('[aria-label="删除 Provider A"]').trigger('click')
    await flushPromises()
    const dialog = wrapper.getComponent(ConfirmDialog)
    expect(dialog.props('message')).toContain('Provider A')
    expect(dialog.props('errorMessage')).toBeNull()
    state.busy.value = true
    await nextTick()
    dialog.vm.$emit('confirm')
    await flushPromises()
    expect(state.remove).toHaveBeenCalledTimes(1)

    state.busy.value = false
    state.remove.mockImplementationOnce(async () => {
      state.error.value = null
      return { providers: [], message: 'Provider 已删除。' }
    })
    await nextTick()
    await wrapper.get('[aria-label="确认操作"]').trigger('click')
    await flushPromises()
    expect(state.remove).toHaveBeenLastCalledWith('provider-a')
    expect(dialog.props('open')).toBe(false)

    state.error.value = { code: 'EXTERNAL_MODIFICATION', message: '配置已被外部修改。' }
    await nextTick()
    expect(wrapper.get('[aria-label="Provider 详情"]').text()).toContain('配置已被外部修改')
    wrapper.unmount()
  })

  it('shows the selected Provider details and actions in the right pane', () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView)
    const detail = wrapper.get('[aria-label="所选 Provider 详情"]')

    expect(detail.text()).toContain('Provider A')
    expect(detail.text()).toContain('provider-a')
    expect(detail.text()).toContain('https://provider-a.example.test/v1')
    expect(detail.text()).toContain('responses')
    expect(detail.text()).toContain('gpt-5.6-sol')
    expect(detail.text()).toContain('当前地址：主用地址')
    expect(detail.text()).toContain('当前密钥：主用密钥')
    expect(detail.find('[aria-label="编辑所选 Provider"]').exists()).toBe(true)
  })

  it('forwards detail Fast changes without copying Provider state in the view', async () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView)

    wrapper.getComponent(ProviderPreferenceControls).vm.$emit('update-fast', true)
    await nextTick()

    expect(state.updateFast).toHaveBeenCalledWith('provider-a', true)
    expect(state.selectedProvider.value?.fastEnabled).toBe(false)
  })

  it('independently selects and manages Base URLs and API Keys', async () => {
    const state = controller()
    const keyManager = apiKeyManagerController()
    mockUseProviders.mockReturnValue(state)
    mockUseProviderApiKeyManager.mockReturnValue(keyManager)
    const wrapper = mount(ProvidersView)

    wrapper.getComponent(ProviderEndpointControls).vm.$emit('select', 'url-backup')
    wrapper.getComponent(ProviderCredentialControls).vm.$emit('select', 'key-backup')
    expect(state.selectBaseUrl).toHaveBeenCalledWith('provider-a', 'url-backup')
    expect(state.selectApiKey).toHaveBeenCalledWith('provider-a', 'key-backup')

    wrapper.getComponent(ProviderEndpointControls).vm.$emit('manage')
    await nextTick()
    wrapper.getComponent(ProviderBaseUrlManagerDialog).vm.$emit('save', [
      { id: 'url-primary', name: '主用地址', url: 'https://provider-a.example.test/v1' },
    ])
    await flushPromises()
    expect(state.saveBaseUrls).toHaveBeenCalledWith('provider-a', [
      { id: 'url-primary', name: '主用地址', url: 'https://provider-a.example.test/v1' },
    ])

    wrapper.getComponent(ProviderCredentialControls).vm.$emit('manage')
    await flushPromises()
    expect(keyManager.load).toHaveBeenCalledWith('provider-a')
    wrapper.getComponent(ProviderApiKeyManagerDialog).vm.$emit('save')
    await flushPromises()
    expect(keyManager.save).toHaveBeenCalledOnce()
    expect(wrapper.findComponent(ProviderApiKeyManagerDialog).exists()).toBe(false)
    expect(keyManager.clear).toHaveBeenCalledOnce()
    expect(wrapper.text()).toContain('API Key 已保存。')
  })

  it('keeps the API Key manager open when saving does not succeed', async () => {
    const state = controller()
    const keyManager = apiKeyManagerController()
    keyManager.save.mockResolvedValue(undefined)
    mockUseProviders.mockReturnValue(state)
    mockUseProviderApiKeyManager.mockReturnValue(keyManager)
    const wrapper = mount(ProvidersView)

    wrapper.getComponent(ProviderCredentialControls).vm.$emit('manage')
    await flushPromises()
    wrapper.getComponent(ProviderApiKeyManagerDialog).vm.$emit('save')
    await flushPromises()

    expect(keyManager.save).toHaveBeenCalledOnce()
    expect(wrapper.findComponent(ProviderApiKeyManagerDialog).exists()).toBe(true)
    expect(keyManager.clear).not.toHaveBeenCalled()
  })

  it('confirms before importing the current auth.json key', async () => {
    const state = controller()
    const active = provider({ isActive: true, apiKeyConfigured: false })
    state.providers.value = [active]
    state.activeProvider.value = active
    state.selectedProvider.value = active
    state.currentAuthImportAvailable.value = true
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView, { attachTo: document.body })

    await wrapper.get('[aria-label="导入当前 auth.json 密钥"]').trigger('click')
    expect(state.importCurrentKey).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('导入 Provider A 的当前密钥')
    await wrapper.get('[name="import-api-key-name"]').setValue('当前密钥')
    await wrapper.get('[aria-label="确认导入当前密钥"]').trigger('click')
    await flushPromises()

    expect(state.importCurrentKey).toHaveBeenCalledWith('provider-a', '当前密钥')
  })

  it('shows switch success, failure, and external conflict messages', async () => {
    const state = controller()
    mockUseProviders.mockReturnValue(state)
    const wrapper = mount(ProvidersView)

    await wrapper.get('[aria-label="使用 Provider A"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('请重启 Codex 后生效')

    state.successMessage.value = null
    state.error.value = { code: 'SWITCH_FAILED', message: '切换失败。' }
    await nextTick()
    expect(wrapper.text()).toContain('切换失败。')

    state.error.value = { code: 'EXTERNAL_MODIFICATION', message: '配置已被外部修改，请重新加载。' }
    await nextTick()
    expect(wrapper.text()).toContain('配置已被外部修改，请重新加载。')
  })

  it('starts API testing directly but requires confirmation before starting Codex testing', async () => {
    const state = controller()
    const availability = availabilityController()
    mockUseProviders.mockReturnValue(state)
    mockUseProviderAvailability.mockReturnValue(availability)
    const wrapper = mount(ProvidersView, { attachTo: document.body })

    await wrapper.get('[aria-label="测试 Provider A 的 API 可用性"]').trigger('click')
    expect(availability.testApi).toHaveBeenCalledWith('provider-a', false)

    await wrapper.get('[aria-label="运行 Provider A 的 Codex 兼容性测试"]').trigger('click')
    expect(availability.testCodex).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('先检测本机 Codex 能力并运行隔离安全预检')
    expect(wrapper.text()).toContain('token 消耗')

    await wrapper.get('[aria-label="确认操作"]').trigger('click')
    expect(availability.testCodex).toHaveBeenCalledWith('provider-a', false)
  })

  it('uses the enabled network proxy mode for API and confirmed Codex tests', async () => {
    const state = controller()
    const availability = availabilityController()
    mockUseProviders.mockReturnValue(state)
    mockUseProviderAvailability.mockReturnValue(availability)
    const wrapper = mount(ProvidersView, {
      attachTo: document.body,
      props: { networkProxyEnabled: true },
    })

    const panel = wrapper.getComponent(ProviderAvailabilityPanel)
    expect(panel.props('networkProxyEnabled')).toBe(true)

    panel.vm.$emit('testApi', true)
    expect(availability.testApi).toHaveBeenCalledWith('provider-a', true)

    panel.vm.$emit('requestCodexTest', true)
    await nextTick()
    await wrapper.get('[aria-label="确认操作"]').trigger('click')
    expect(availability.testCodex).toHaveBeenCalledWith('provider-a', true)
  })

  it('shares the availability busy state with Provider mutations while keeping selection available', () => {
    const state = controller()
    const availability = availabilityController()
    availability.busy.value = true
    availability.runningKind.value = 'api'
    availability.runningProviderId.value = 'provider-a'
    mockUseProviders.mockReturnValue(state)
    mockUseProviderAvailability.mockReturnValue(availability)
    const wrapper = mount(ProvidersView)

    expect(wrapper.get('[aria-label="编辑所选 Provider"]').attributes('disabled')).toBeDefined()
    expect(wrapper.get('[aria-label="编辑 Provider A"]').attributes('disabled')).toBeDefined()
    expect(wrapper.find('[aria-label="取消 Provider A 的 API 可用性测试"]').exists()).toBe(true)
    expect(wrapper.get('[aria-label="选择 Provider A"]').attributes('disabled')).toBeUndefined()
  })

  it('invalidates session test results when the Provider fingerprint changes', async () => {
    const state = controller()
    const availability = availabilityController()
    mockUseProviders.mockReturnValue(state)
    mockUseProviderAvailability.mockReturnValue(availability)
    mount(ProvidersView)

    state.fingerprints.value = {
      ...fingerprints,
      config: { ...fingerprints.config, sha256: 'changed' },
    }
    await nextTick()

    expect(availability.invalidateAll).toHaveBeenCalledOnce()
  })
})
