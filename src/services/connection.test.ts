import { beforeEach, describe, expect, it, vi } from 'vitest'
import * as relay from './tauri'

const invoke = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/api/core', () => ({ invoke }))

describe('连接档案 IPC', () => {
  beforeEach(() => invoke.mockReset())
  it('通过专用边界读取摘要并显式绑定，不发送密钥值', async () => {
    invoke.mockResolvedValue({ success: true, data: { profiles: [] } })
    await relay.listConnectionProfiles()
    expect(invoke).toHaveBeenLastCalledWith('list_connection_profiles')
    const input = { target: 'one', connectionId: 'connection', baseUrlId: 'url', apiKeyId: 'key', expectedFiles: {} as never }
    await relay.bindCliConnection(input)
    expect(invoke).toHaveBeenLastCalledWith('bind_cli_connection', { input })
    expect(JSON.stringify(invoke.mock.calls)).not.toContain('apiKey"')
  })
})
