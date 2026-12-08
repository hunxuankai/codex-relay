import { effectScope } from 'vue'
import { describe, expect, it, vi } from 'vitest'
import { useModelGroups, type ModelGroupsClient } from './useModelGroups'
import type { ModelDiscoveryBatch } from '../types/modelGroups'

describe('模型分组工作流', () => {
  it('清除后不应用晚返回的旧计划，也不清空新的发现批次', async () => {
    let complete!: (value: { id: string; profileNames: string[] }) => void
    const batch: ModelDiscoveryBatch = { id: 'old', connectionId: 'connection', baseUrlId: 'url', revision: 1, fetchedAt: '2026-12-08', running: false, stale: false, results: [], groups: [] }
    const client: ModelGroupsClient = {
      startCliModelDiscovery: vi.fn().mockResolvedValueOnce(batch).mockResolvedValue({ ...batch, id: 'new' }),
      getCliModelDiscovery: vi.fn(), cancelCliModelDiscovery: vi.fn(), listCliModelGroups: vi.fn().mockResolvedValue([]),
      prepareCliModelGroups: vi.fn().mockImplementation(() => new Promise(resolve => { complete = resolve })),
      applyCliModelGroups: vi.fn().mockResolvedValue([]), getCliModelGroupCommand: vi.fn(),
    }
    const scope = effectScope()
    const state = scope.run(() => useModelGroups(client))!
    await state.start({ connectionId: 'connection', baseUrlId: 'url', useProxy: false })
    const applying = state.apply([{ groupId: 'group', profileName: 'one', keyId: 'key', model: 'model-a', reuseExisting: false }])
    state.clear()
    await state.start({ connectionId: 'connection', baseUrlId: 'other', useProxy: false })
    complete({ id: 'old-plan', profileNames: ['one'] })
    expect(await applying).toBe(false)
    expect(client.applyCliModelGroups).not.toHaveBeenCalled()
    expect(state.batch.value?.id).toBe('new')
    scope.stop()
  })
  it('清除挂起启动后释放操作态，取消晚返回的批次且允许重新获取', async () => {
    let complete!: (value: ModelDiscoveryBatch) => void
    const batch: ModelDiscoveryBatch = { id: 'late', connectionId: 'connection', baseUrlId: 'url', revision: 1, fetchedAt: '2026-12-08', running: true, stale: false, results: [], groups: [] }
    const client: ModelGroupsClient = { startCliModelDiscovery: vi.fn().mockImplementationOnce(() => new Promise(resolve => { complete = resolve })).mockResolvedValue({ ...batch, id: 'new', running: false }), getCliModelDiscovery: vi.fn(), cancelCliModelDiscovery: vi.fn().mockResolvedValue(undefined), listCliModelGroups: vi.fn().mockResolvedValue([]), prepareCliModelGroups: vi.fn(), applyCliModelGroups: vi.fn(), getCliModelGroupCommand: vi.fn() }
    const scope = effectScope()
    const state = scope.run(() => useModelGroups(client))!
    const first = state.start({ connectionId: 'connection', baseUrlId: 'url', useProxy: false })
    state.clear()
    complete(batch)
    await first
    expect(state.busy.value).toBe(false)
    expect(state.batch.value).toBeNull()
    expect(client.cancelCliModelDiscovery).toHaveBeenCalledWith('late')
    await state.start({ connectionId: 'connection', baseUrlId: 'other', useProxy: false })
    expect(state.batch.value?.id).toBe('new')
    scope.stop()
  })
  it('获取只产生预览，显式应用才写入，复制只请求命令', async () => {
    const batch: ModelDiscoveryBatch = { id: 'batch', connectionId: 'connection', baseUrlId: 'url', revision: 1, fetchedAt: '2026-12-08', running: false, stale: false, results: [{ keyId: 'key', keyName: '主 Key', status: 'success', models: ['model-a'], message: null }], groups: [{ id: 'group', keyIds: ['key'], models: ['model-a'] }] }
    const client: ModelGroupsClient = {
      startCliModelDiscovery: vi.fn().mockResolvedValue(batch), getCliModelDiscovery: vi.fn(), cancelCliModelDiscovery: vi.fn().mockResolvedValue(undefined), listCliModelGroups: vi.fn().mockResolvedValue([]), prepareCliModelGroups: vi.fn().mockResolvedValue({ id: 'plan', profileNames: ['one'] }), applyCliModelGroups: vi.fn().mockResolvedValue([]), getCliModelGroupCommand: vi.fn().mockResolvedValue('codex -p one -m model-a'),
    }
    const writeText = vi.fn().mockResolvedValue(undefined)
    const scope = effectScope()
    const state = scope.run(() => useModelGroups(client, writeText))!
    await state.start({ connectionId: 'connection', baseUrlId: 'url', useProxy: false })
    expect(state.batch.value?.groups).toHaveLength(1)
    expect(client.prepareCliModelGroups).not.toHaveBeenCalled()
    expect(client.applyCliModelGroups).not.toHaveBeenCalled()
    await state.apply([{ groupId: 'group', profileName: 'one', keyId: 'key', model: 'model-a', reuseExisting: false }])
    expect(client.prepareCliModelGroups).toHaveBeenCalledOnce()
    expect(client.applyCliModelGroups).toHaveBeenCalledWith('plan')
    await state.copy('one', 'model-a')
    expect(writeText).toHaveBeenCalledWith('codex -p one -m model-a')
    expect(client.applyCliModelGroups).toHaveBeenCalledOnce()
    scope.stop()
  })
})
