import { effectScope } from 'vue'
import { describe, expect, it, vi } from 'vitest'
import { useConnections } from './useConnections'
import type { ConnectionList } from '../types/connection'

describe('useConnections', () => {
  it('保存期间的刷新排到保存之后，不让旧读取丢弃保存结果', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const initial: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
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
  it('忽略旧刷新和卸载后的返回', async () => {
    const responses: Array<(value: ConnectionList) => void> = []
    const client = { listConnectionProfiles: vi.fn(() => new Promise<ConnectionList>(resolve => responses.push(resolve))) }
    const scope = effectScope()
    const state = scope.run(() => useConnections(client))!
    const one = state.refresh()
    const two = state.refresh()
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const latest: ConnectionList = { profiles: [], globalBindings: {}, cliBindings: {}, fingerprints: { config: missing, auth: missing, providers: missing, preferences: missing } }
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
})
