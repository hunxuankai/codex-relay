import { beforeEach, describe, expect, it, vi } from 'vitest'
import * as relay from './tauri'

const invoke = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/api/core', () => ({ invoke }))

describe('连接档案 IPC', () => {
  beforeEach(() => invoke.mockReset())
  it('创建命令透传输入，并把后端配置冲突转换为可处理的错误', async () => {
    const missing = { exists: false, len: 0, modifiedUnixMillis: null, sha256: null }
    const input = {
      name: '新档案', baseUrlName: '主地址', baseUrl: 'https://connection.test/v1',
      apiKeyName: '主密钥', apiKey: 'test-key-connection-not-real',
      expectedFiles: { config: missing, auth: missing, providers: missing, preferences: missing },
    }
    invoke.mockResolvedValue({ success: false, error: {
      code: 'EXTERNAL_MODIFICATION_CONFLICT', message: '关联配置或凭据已变化，请刷新后核对再保存。',
    } })
    await expect(relay.createConnectionProfile(input)).rejects.toMatchObject({
      code: 'EXTERNAL_MODIFICATION_CONFLICT', message: '关联配置或凭据已变化，请刷新后核对再保存。',
    })
    expect(invoke).toHaveBeenLastCalledWith('create_connection_profile', { input })
  })
  it('通过专用边界读取摘要并显式绑定，不发送密钥值', async () => {
    invoke.mockResolvedValue({ success: true, data: { profiles: [] } })
    await relay.listConnectionProfiles()
    expect(invoke).toHaveBeenLastCalledWith('list_connection_profiles')
    const input = { target: 'one', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'key', expectedFiles: {} as never }
    await relay.bindCliConnection(input)
    expect(invoke).toHaveBeenLastCalledWith('bind_cli_connection', { input })
    expect(JSON.stringify(invoke.mock.calls)).not.toContain('apiKey"')
  })
  it('修复边界只传目标基线、处理会话和所选 ID', async () => {
    invoke.mockResolvedValue({ success: true, data: {} })
    const prepare = { scope: 'cli' as const, target: 'one', observation: 'sha', expectedFiles: {} as never }
    await relay.prepareConnectionReferenceRepair(prepare)
    expect(invoke).toHaveBeenLastCalledWith('prepare_connection_reference_repair', { input: prepare })
    await relay.clearMissingConnectionReference('lease')
    expect(invoke).toHaveBeenLastCalledWith('clear_missing_connection_reference', { repairToken: 'lease' })
    const input = { repairToken: 'lease2', connectionId: 'c', baseUrlId: 'u', apiKeyId: 'k', authMode: 'bearerToken' as const }
    await relay.rebindConnectionReference(input)
    expect(invoke).toHaveBeenLastCalledWith('rebind_connection_reference', { input })
    expect(JSON.stringify(invoke.mock.calls)).not.toContain('apiKey"')
  })
  it('应用 CLI Profile 模型命令只传 profileName、modelId 与文件基线', async () => {
    invoke.mockResolvedValue({ success: true, data: { profiles: [] } })
    const input = { profileName: 'agentrouter', modelId: 'gpt-6.2-astra', expectedFiles: {} as never }
    await relay.applyCliProfileModel(input)
    expect(invoke).toHaveBeenLastCalledWith('apply_cli_profile_model', { input })
    expect(JSON.stringify(invoke.mock.calls)).not.toContain('apiKey"')
  })
  it('应用 CLI Profile 推理等级命令支持设置与恢复继承默认，只传安全参数', async () => {
    invoke.mockResolvedValue({ success: true, data: { profiles: [] } })
    const setInput = { profileName: 'agentrouter', reasoningEffort: 'high', expectedFiles: {} as never }
    await relay.applyCliProfileReasoningEffort(setInput)
    expect(invoke).toHaveBeenLastCalledWith('apply_cli_profile_reasoning_effort', { input: setInput })
    const clearInput = { profileName: 'agentrouter', reasoningEffort: null, expectedFiles: {} as never }
    await relay.applyCliProfileReasoningEffort(clearInput)
    expect(invoke).toHaveBeenLastCalledWith('apply_cli_profile_reasoning_effort', { input: clearInput })
    expect(JSON.stringify(invoke.mock.calls)).not.toContain('apiKey"')
  })
})
