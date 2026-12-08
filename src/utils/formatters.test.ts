import { describe, expect, it } from 'vitest'
import { extractUrlHost, formatBackupOperation, formatLocalDateTime } from './formatters'

describe('formatters', () => {
  it('maps known backup operations to readable Chinese labels and preserves unknown ones', () => {
    expect(formatBackupOperation('switch_provider')).toBe('切换当前 Provider')
    expect(formatBackupOperation('apply_cli_model_groups')).toBe('应用 CLI 模型分组')
    expect(formatBackupOperation('custom_future_op')).toBe('custom_future_op')
  })

  it('formats valid ISO timestamps and safely handles invalid or empty inputs', () => {
    expect(formatLocalDateTime('2026-12-09T09:30:00Z')).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/)
    expect(formatLocalDateTime(null)).toBe('时间未知')
    expect(formatLocalDateTime('not-a-date')).toBe('not-a-date')
  })

  it('extracts host and path safely for display', () => {
    expect(extractUrlHost('https://api.example.test/v1')).toBe('api.example.test/v1')
    expect(extractUrlHost('https://api.example.test/')).toBe('api.example.test')
    expect(extractUrlHost('')).toBe('未设置地址')
    expect(extractUrlHost('not a url')).toBe('not a url')
  })
})
