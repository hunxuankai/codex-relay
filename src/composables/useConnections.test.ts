import { effectScope } from 'vue'
import { describe, expect, it, vi } from 'vitest'
import { useConnections } from './useConnections'
import { RelayCommandError } from '../services/tauri'
import type { ConnectionList } from '../types/connection'

describe('useConnections', () => {
  it('刷新读取失败后不再保留旧健康状态或允许基于旧目录提交', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const catalog: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [], fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
    const client = { listConnectionProfiles: vi.fn().mockResolvedValueOnce(catalog).mockRejectedValue(new Error('invalid config')) }
    const scope = effectScope()
    const state = scope.run(() => useConnections(client))!
    await state.refresh()
    await state.refresh()
    const operation = vi.fn()
    expect(state.catalog.value).toBeNull()
    expect(state.error.value).toContain('无法读取')
    expect(await state.mutate(operation)).toBe(false)
    expect(operation).not.toHaveBeenCalled()
    scope.stop()
  })
  it('保存期间的刷新排到保存之后，不让旧读取丢弃保存结果', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const initial: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [], fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
    const updated = { ...initial, profiles: [{ id: 'new', name: '新档案', baseUrls: [], apiKeys: [], revision: 1 }] }
    const client = { listConnectionProfiles: vi.fn().mockResolvedValueOnce(initial).mockResolvedValue(updated) }
    const scope = effectScope()
    const state = scope.run(() => useConnections(client))!
    await state.refresh()
    let complete!: (value: ConnectionList) => void
    const saving = state.mutate(() => new Promise(resolve => { complete = resolve }))
    await state.refresh()
    expect(client.listConnectionProfiles).toHaveBeenCalledTimes(1)
    complete(updated)
    expect(await saving).toBe(true)
    expect(state.catalog.value?.profiles[0]?.id).toBe('new')
    expect(state.busy.value).toBe(false)
    scope.stop()
  })
  it('创建遇到配置冲突后结束加载、显示安全错误，并允许重试', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const initial: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [], fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
    const scope = effectScope()
    const state = scope.run(() => useConnections({ listConnectionProfiles: vi.fn().mockResolvedValue(initial) }))!
    try {
      await state.refresh()
      let fail!: (error: Error) => void
      const saving = state.mutate(() => new Promise((_resolve, reject) => { fail = reject }))
      expect(state.busy.value).toBe(true)
      fail(new RelayCommandError('EXTERNAL_MODIFICATION_CONFLICT', '关联配置或凭据已变化，请刷新后核对再保存。'))
      expect(await saving).toBe(false)
      expect(state.busy.value).toBe(false)
      expect(state.error.value).toBe('关联配置或凭据已变化，请刷新后核对再保存。')
      expect(state.catalog.value).toEqual(initial)

      const updated = { ...initial, profiles: [{ id: 'new', name: '新档案', baseUrls: [], apiKeys: [], revision: 1 }] }
      expect(await state.mutate(async () => updated)).toBe(true)
      expect(state.busy.value).toBe(false)
      expect(state.error.value).toBeNull()
      expect(state.catalog.value?.profiles[0]?.id).toBe('new')
    } finally {
      scope.stop()
    }
  })
  it('保存失败后的排队刷新保留错误，手动刷新后才清除', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const initial: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [], fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
    const updated: ConnectionList = { ...initial, fingerprints: { ...initial.fingerprints, config: { exists: true, len: 2, modifiedUnixMillis: 2, sha256: 'new-config' } } }
    const client = { listConnectionProfiles: vi.fn().mockResolvedValueOnce(initial).mockResolvedValue(updated) }
    const scope = effectScope()
    const state = scope.run(() => useConnections(client))!
    try {
      await state.refresh()
      let fail!: (error: Error) => void
      const saving = state.mutate(() => new Promise((_resolve, reject) => { fail = reject }))
      await state.refresh()
      const message = '关联配置或凭据已变化，请刷新后核对再保存。'
      fail(new RelayCommandError('EXTERNAL_MODIFICATION_CONFLICT', message))
      expect(await saving).toBe(false)
      expect(state.catalog.value).toEqual(updated)
      expect(state.busy.value).toBe(false)
      expect(state.error.value).toBe(message)
      await state.refresh()
      expect(state.error.value).toBeNull()
    } finally {
      scope.stop()
    }
  })
  it('忽略旧刷新和卸载后的返回', async () => {
    const responses: Array<(value: ConnectionList) => void> = []
    const client = { listConnectionProfiles: vi.fn(() => new Promise<ConnectionList>(resolve => responses.push(resolve))) }
    const scope = effectScope()
    const state = scope.run(() => useConnections(client))!
    const one = state.refresh()
    const two = state.refresh()
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const latest: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [], fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
    responses[1]!(latest)
    await two
    responses[0]!({ ...latest, profiles: [{ id: 'old', name: '旧档案', baseUrls: [], apiKeys: [], revision: 0 }] })
    await one
    expect(state.catalog.value?.profiles).toEqual([])
    const last = state.refresh()
    scope.stop()
    responses[2]!({ ...latest, profiles: [{ id: 'late', name: '晚返回', baseUrls: [], apiKeys: [], revision: 0 }] })
    await last
    expect(state.catalog.value?.profiles).toEqual([])
  })
  it('专用修复保存的权威结果使较早的列表刷新失效', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const catalog: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, modelOptions: [], referenceStates: [], fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
    let resolve!: (value: ConnectionList) => void
    const scope = effectScope()
    const state = scope.run(() => useConnections({ listConnectionProfiles: () => new Promise(done => { resolve = done }) }))!
    const pending = state.refresh()
    state.acceptSaved({ ...catalog, profiles: [{ id: 'saved', name: '已保存', baseUrls: [], apiKeys: [], revision: 1 }] })
    resolve(catalog)
    await pending
    expect(state.catalog.value?.profiles[0]?.id).toBe('saved')
    expect(state.loading.value).toBe(false)
    scope.stop()
  })
})
