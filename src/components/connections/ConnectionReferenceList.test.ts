import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import type { ConnectionReferenceState } from '../../types/connection'
import ConnectionReferenceList, { type ConnectionReferenceListItem } from './ConnectionReferenceList.vue'

const matchedGlobal: ConnectionReferenceState = {
  scope: 'global',
  target: 'provider-a',
  connectionId: 'conn-1',
  targetName: '主力路由',
  status: 'matched',
  reasons: [],
  actualAuthMode: null,
  observation: 'obs-1',
}

const missingCli: ConnectionReferenceState = {
  scope: 'cli',
  target: 'old-profile',
  connectionId: 'conn-1',
  targetName: null,
  status: 'missingTarget',
  reasons: ['targetMissing'],
  actualAuthMode: null,
  observation: 'missing',
}

const modifiedCli: ConnectionReferenceState = {
  scope: 'cli',
  target: 'work-prod',
  connectionId: 'conn-1',
  targetName: null,
  status: 'modified',
  reasons: ['authModeChanged'],
  actualAuthMode: 'bearerToken',
  observation: 'obs-2',
}

describe('ConnectionReferenceList', () => {
  it('以结构化行展示正常与异常关联，异常行直接展示原因且操作按钮不在 ElTag 内部', async () => {
    const items: ConnectionReferenceListItem[] = [
      {
        scope: 'global',
        target: 'provider-a',
        label: '全局：主力路由（provider-a） · 正常关联',
        state: matchedGlobal,
      },
      {
        scope: 'cli',
        target: 'old-profile',
        label: 'CLI：old-profile · 目标已不存在',
        state: missingCli,
      },
      {
        scope: 'cli',
        target: 'work-prod',
        label: 'CLI：work-prod · 配置已变化',
        state: modifiedCli,
      },
      {
        scope: 'cli',
        target: 'unverified-cli',
        label: 'CLI：unverified-cli · 暂无法核验',
      },
    ]

    const wrapper = mount(ConnectionReferenceList, {
      props: { items, busy: false },
    })

    expect(wrapper.findAll('.el-tag button')).toHaveLength(0)
    expect(wrapper.text()).toContain('全局：主力路由（provider-a） · 正常关联')
    expect(wrapper.text()).toContain('CLI：old-profile · 目标已不存在')
    expect(wrapper.text()).toContain('目标配置已不存在，旧关联记录仍保留。')
    expect(wrapper.text()).toContain('实际认证方式与关联记录不同。')
    expect(wrapper.text()).toContain('CLI：unverified-cli · 暂无法核验')

    await wrapper.get('[aria-label="定位 全局 provider-a"]').trigger('click')
    expect(wrapper.emitted('locate')).toEqual([['global', 'provider-a']])

    await wrapper.get('[aria-label="处理 CLI old-profile 的关联"]').trigger('click')
    await wrapper.get('[aria-label="处理 CLI work-prod 的关联"]').trigger('click')
    expect(wrapper.emitted('repair')).toEqual([[missingCli], [modifiedCli]])

    wrapper.unmount()
  })

  it('无关联记录时展示可安全删除说明', () => {
    const wrapper = mount(ConnectionReferenceList, {
      props: { items: [], busy: false },
    })
    expect(wrapper.text()).toContain('暂未被全局配置或 CLI Profiles 引用，可安全删除。')
    wrapper.unmount()
  })
})
