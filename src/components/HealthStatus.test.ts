import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import type { HealthReport } from '../types/health'
import HealthStatus from './HealthStatus.vue'

function report(level: HealthReport['level']): HealthReport {
  return {
    level,
    configDirectory: 'C:\\test\\codex',
    currentProvider: 'provider-a',
    generatedAt: '2026-07-20T00:00:00+08:00',
    checks: [
      {
        id: 'codex-cli',
        label: 'Codex CLI',
        level: 'warning',
        message: '未找到 codex 命令，但不影响 Provider 管理。',
      },
    ],
  }
}

describe('HealthStatus', () => {
  it.each([
    ['normal', '正常'],
    ['warning', '警告'],
    ['error', '错误'],
  ] as const)('renders the %s summary state', (level, label) => {
    const wrapper = mount(HealthStatus, {
      props: { report: report(level), loading: false, busy: false, errorMessage: null },
    })

    expect(wrapper.get('[aria-label="自检状态"]').text()).toContain(label)
  })

  it('keeps a missing Codex CLI as a visible warning and can rerun checks', async () => {
    const wrapper = mount(HealthStatus, {
      props: { report: report('warning'), loading: false, busy: false, errorMessage: null },
    })

    const cliCheck = wrapper.get('[data-check-id="codex-cli"]')
    expect(cliCheck.attributes('data-level')).toBe('warning')
    expect(cliCheck.text()).toContain('不影响 Provider 管理')

    await wrapper.get('[aria-label="重新运行完整自检"]').trigger('click')
    expect(wrapper.emitted('rerun')).toHaveLength(1)
  })

  it('orders errors before warnings before normal checks and expands details, suggestion, and actions', async () => {
    const detailedReport: HealthReport = {
      level: 'error',
      configDirectory: 'C:\\test\\codex',
      currentProvider: 'provider-a',
      generatedAt: '2026-12-13T18:50:00+08:00',
      checks: [
        {
          id: 'bootstrap',
          label: '应用目录',
          level: 'normal',
          message: '应用数据目录和默认文件已就绪。',
        },
        {
          id: 'external-modification',
          label: '外部修改',
          level: 'warning',
          message: '检测到 1 个受管配置文件在基线后发生了变化。',
          details: ['config.toml：内容已变更'],
          suggestion: '核对无误后点击「确认并更新基线」即可消除警告。',
          actions: [
            { kind: 'acknowledge-external-modification', label: '确认并更新基线' },
            { kind: 'open-config-directory', label: '打开配置目录' },
          ],
        },
        {
          id: 'config-parse',
          label: 'Codex 配置',
          level: 'error',
          message: '无法解析 config.toml。',
          details: ['检测文件：config.toml', '错误位置：第 4 行附近存在 TOML 语法错误'],
          suggestion: '请修复语法错误或从备份恢复。',
          actions: [{ kind: 'open-backups', label: '前往备份恢复' }],
        },
        {
          id: 'codex-home',
          label: 'Codex 配置目录',
          level: 'normal',
          message: '目录可读写。',
        },
      ],
    }

    const wrapper = mount(HealthStatus, {
      props: { report: detailedReport, loading: false, busy: false, errorMessage: null },
    })

    const orderedIds = wrapper
      .findAll('[data-check-id]')
      .map((item) => item.attributes('data-check-id'))
    expect(orderedIds).toEqual(['config-parse', 'external-modification', 'bootstrap', 'codex-home'])

    const parseCard = wrapper.get('[data-check-id="config-parse"]')
    expect(parseCard.text()).toContain('检测文件：config.toml')
    expect(parseCard.text()).toContain('第 4 行')
    expect(parseCard.text()).toContain('请修复语法错误或从备份恢复。')

    const normalCard = wrapper.get('[data-check-id="bootstrap"]')
    expect(normalCard.find('.check-details').exists()).toBe(false)
    expect(normalCard.find('.check-suggestion').exists()).toBe(false)
    expect(normalCard.find('.check-actions').exists()).toBe(false)

    await wrapper
      .get('[data-check-id="external-modification"] [data-action-kind="acknowledge-external-modification"]')
      .trigger('click')
    await wrapper
      .get('[data-check-id="config-parse"] [data-action-kind="open-backups"]')
      .trigger('click')

    expect(wrapper.emitted('action')).toEqual([
      ['acknowledge-external-modification'],
      ['open-backups'],
    ])
  })
})
