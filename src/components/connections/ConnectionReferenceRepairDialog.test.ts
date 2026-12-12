import { flushPromises, mount } from '@vue/test-utils'
import { ElDialog, ElSelect } from 'element-plus'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import ConnectionReferenceRepairDialog from './ConnectionReferenceRepairDialog.vue'
import type { ConnectionList, ConnectionReferenceState } from '../../types/connection'

const commands = vi.hoisted(() => ({ prepareConnectionReferenceRepair: vi.fn(), clearMissingConnectionReference: vi.fn(), rebindConnectionReference: vi.fn(), listConnectionProfiles: vi.fn() }))
vi.mock('../../services/tauri', async original => ({ ...await original<typeof import('../../services/tauri')>(), ...commands }))
const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
const reference: ConnectionReferenceState = { scope: 'cli', target: 'one', connectionId: 'shared', targetName: null, status: 'modified', reasons: ['authModeChanged', 'fileChanged'], actualAuthMode: 'bearerToken', observation: 'observed' }
const catalog: ConnectionList = {
  profiles: [{ id: 'shared', name: '共享档案', revision: 1, baseUrls: [{ id: 'url', name: '主地址', url: 'https://shared.test/v1' }], apiKeys: [{ id: 'key', name: '主用' }] }],
  globalBindings: {}, cliBindings: { one: { connectionId: 'shared', baseUrlId: 'url', apiKeyId: 'key', authMode: 'envKey' } },
  modelOptions: [], referenceStates: [reference], fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing },
}
const wrappers: Array<{ unmount(): void }> = []
function render(row = reference) {
  const wrapper = mount(ConnectionReferenceRepairDialog, { props: { reference: row, catalog: { ...catalog, referenceStates: [row] } } })
  wrappers.push(wrapper)
  return wrapper
}
beforeEach(() => {
  vi.resetAllMocks()
  commands.prepareConnectionReferenceRepair.mockImplementation(async input => ({ repairToken: 'lease', reference: { ...reference, ...input, status: input.observation === 'missing' ? 'missingTarget' : 'modified' }, canClear: input.observation === 'missing', canRebind: input.observation !== 'missing' }))
  commands.clearMissingConnectionReference.mockResolvedValue(catalog)
  commands.rebindConnectionReference.mockResolvedValue(catalog)
  commands.listConnectionProfiles.mockResolvedValue(catalog)
})
afterEach(() => wrappers.splice(0).forEach(wrapper => wrapper.unmount()))

describe('异常引用处理', () => {
  it('展示安全差异和实际方式，确认后只提交档案条目 ID', async () => {
    const wrapper = render()
    await flushPromises()
    expect(wrapper.text()).toContain('实际认证方式与关联记录不同')
    const auth = wrapper.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === '修复认证方式')!
    expect(auth.props('modelValue')).toBe('bearerToken')
    expect(commands.rebindConnectionReference).not.toHaveBeenCalled()
    await wrapper.get('[aria-label="确认重新关联 one"]').trigger('click')
    await flushPromises()
    expect(commands.rebindConnectionReference).toHaveBeenCalledWith({ repairToken: 'lease', connectionId: 'shared', baseUrlId: 'url', apiKeyId: 'key', authMode: 'bearerToken' })
    expect(wrapper.emitted('saved')).toEqual([[catalog]])
  })

  it('目标缺失只提供清理，重复点击不重复写入，失败保留对话框并要求重新核对', async () => {
    const wrapper = render({ ...reference, status: 'missingTarget', reasons: ['targetMissing'], observation: 'missing' })
    await flushPromises()
    expect(wrapper.text()).toContain('仅移除这条关联记录')
    expect(wrapper.findAllComponents(ElSelect)).toHaveLength(0)
    let fail!: (error: Error) => void
    commands.clearMissingConnectionReference.mockReturnValueOnce(new Promise((_resolve, reject) => { fail = reject }))
    const button = wrapper.get('[aria-label="确认清理 one"]')
    await button.trigger('click')
    await button.trigger('click')
    expect(commands.clearMissingConnectionReference).toHaveBeenCalledTimes(1)
    fail(new Error('changed'))
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toContain('重新核对')
    expect(wrapper.getComponent(ElDialog).props('modelValue')).toBe(true)
    expect(wrapper.emitted('saved')).toBeUndefined()
    const refreshed = { ...catalog, referenceStates: [{ ...reference, status: 'missingTarget' as const, observation: 'missing' }] }
    commands.listConnectionProfiles.mockResolvedValue(refreshed)
    await wrapper.findAll('button').find(button => button.text() === '重新核对')!.trigger('click')
    await flushPromises()
    expect(commands.prepareConnectionReferenceRepair).toHaveBeenLastCalledWith({ scope: 'cli', target: 'one', observation: 'missing', expectedFiles: refreshed.fingerprints })
    await wrapper.get('[aria-label="确认清理 one"]').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('saved')).toEqual([[catalog]])
  })

  it('关闭后准备晚响应不得恢复旧处理会话', async () => {
    let resolve!: (value: unknown) => void
    commands.prepareConnectionReferenceRepair.mockReturnValueOnce(new Promise(done => { resolve = done }))
    const wrapper = render()
    await wrapper.setProps({ reference: null })
    resolve({ repairToken: 'late', reference, canClear: false, canRebind: true })
    await flushPromises()
    expect(wrapper.getComponent(ElDialog).props('modelValue')).toBe(false)
    expect(wrapper.find('[aria-label="确认重新关联 one"]').exists()).toBe(false)
  })

  it('认证差异显示登记与实际方式，冲突后重新核对保留所选草稿', async () => {
    const wrapper = render()
    await flushPromises()
    expect(wrapper.text()).toContain('登记方式：环境变量')
    expect(wrapper.text()).toContain('实际方式：配置内 Token')
    const auth = wrapper.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === '修复认证方式')!
    auth.vm.$emit('update:modelValue', 'envKey')
    await flushPromises()
    commands.rebindConnectionReference.mockRejectedValueOnce(new Error('conflict'))
    await wrapper.get('[aria-label="确认重新关联 one"]').trigger('click')
    await flushPromises()
    await wrapper.findAll('button').find(item => item.text() === '重新核对')!.trigger('click')
    await flushPromises()
    const renewedAuth = wrapper.findAllComponents(ElSelect).find(item => item.props('ariaLabel') === '修复认证方式')!
    expect(renewedAuth.props('modelValue')).toBe('envKey')
    expect(commands.rebindConnectionReference).toHaveBeenCalledTimes(1)
  })
})
