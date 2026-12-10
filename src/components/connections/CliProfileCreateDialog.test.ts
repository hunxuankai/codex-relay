import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { ElCheckbox, ElSelect } from 'element-plus'
import type { ConnectionProfile } from '../../types/connection'
import CliProfileCreateDialog from './CliProfileCreateDialog.vue'

const profiles: ConnectionProfile[] = [
  {
    id: 'conn-chatflows',
    name: 'ChatFlows',
    revision: 2,
    baseUrls: [{ id: 'url-main', name: '主地址', url: 'https://chatflows.example.test/v1' }],
    apiKeys: [
      { id: 'key-1', name: '主密钥' },
      { id: 'key-2', name: '备用密钥' },
    ],
  },
]

describe('CliProfileCreateDialog', () => {
  it('自动预选唯一档案与唯一地址，支持多 Key 批量提交且仅传稳定 ID', async () => {
    const wrapper = mount(CliProfileCreateDialog, {
      props: {
        open: true,
        profiles,
        cliBindings: {},
        existingProfileNames: [],
        busy: false,
      },
    })
    await flushPromises()

    expect(wrapper.text()).toContain('全选 Key（已选 2 / 2 把）')
    await wrapper.get('input[aria-label="密钥 主密钥 的 Profile 名称"]').setValue('cf-main')
    await wrapper.get('input[aria-label="密钥 备用密钥 的 Profile 名称"]').setValue('cf-backup')
    await wrapper.get('input[aria-label="可选默认模型"]').setValue('gpt-6-astra')
    await flushPromises()

    expect(wrapper.text()).toContain('codex -p cf-main')
    expect(wrapper.text()).toContain('codex -p cf-backup')

    await wrapper.get('form').trigger('submit')
    await flushPromises()

    const emitted = wrapper.emitted('submit')
    expect(emitted).toHaveLength(1)
    expect(emitted![0]![0]).toEqual({
      connectionId: 'conn-chatflows',
      baseUrlId: 'url-main',
      entries: [
        {
          profileName: 'cf-main',
          apiKeyId: 'key-1',
          authMode: 'bearerToken',
          model: 'gpt-6-astra',
          overwriteExisting: false,
        },
        {
          profileName: 'cf-backup',
          apiKeyId: 'key-2',
          authMode: 'bearerToken',
          model: 'gpt-6-astra',
          overwriteExisting: false,
        },
      ],
    })
    wrapper.unmount()
  })

  it('重名已有受管或未受管 Profile 时默认拦截，显式勾选确认覆盖后放行并支持大小写一键修复', async () => {
    const wrapper = mount(CliProfileCreateDialog, {
      props: {
        open: true,
        profiles,
        cliBindings: {
          chatflows: {
            connectionId: 'conn-chatflows',
            baseUrlId: 'url-main',
            apiKeyId: 'key-1',
            authMode: 'bearerToken',
          },
        },
        existingProfileNames: ['chatflows', 'manual-slot'],
        busy: false,
      },
    })
    await flushPromises()

    // 取消勾选第二把 Key，仅操作第一把 Key
    const key2Checkbox = wrapper
      .findAllComponents(ElCheckbox)
      .find((box) => box.attributes('aria-label') === '选择密钥 备用密钥' || box.text().includes('备用密钥'))!
    key2Checkbox.vm.$emit('update:modelValue', false)
    await flushPromises()

    const nameInput = wrapper.get('input[aria-label="密钥 主密钥 的 Profile 名称"]')
    const submitBtn = () => wrapper.findAll('button[type="submit"]')[0]!

    // 输入仅大小写不同的名称 ChatFlows：拦截并支持一键改回原名
    await nameInput.setValue('ChatFlows')
    await flushPromises()
    expect(submitBtn().attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('仅大小写不同')
    await wrapper.findAll('button').find((btn) => btn.text().includes('改用原名称「chatflows」'))!.trigger('click')
    await flushPromises()
    expect((nameInput.element as HTMLInputElement).value).toBe('chatflows')

    // 同名受管 Profile 未勾选覆盖时禁用提交
    expect(submitBtn().attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('确认覆盖已有 Profile「chatflows」')

    // 勾选覆盖后放行
    const overwriteBox = wrapper
      .findAllComponents(ElCheckbox)
      .find((box) => box.text().includes('确认覆盖已有 Profile「chatflows」'))!
    overwriteBox.vm.$emit('update:modelValue', true)
    await flushPromises()
    expect(submitBtn().attributes('disabled')).toBeUndefined()

    // 切到未受管同名 manual-slot：覆盖勾选复位并再次拦截，勾选后同样放行
    await nameInput.setValue('manual-slot')
    await flushPromises()
    expect(submitBtn().attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('目录中已存在同名未受管文件')
    const unmanagedBox = wrapper
      .findAllComponents(ElCheckbox)
      .find((box) => box.text().includes('确认覆盖已有 Profile「manual-slot」'))!
    unmanagedBox.vm.$emit('update:modelValue', true)
    await flushPromises()
    expect(submitBtn().attributes('disabled')).toBeUndefined()

    // 切换认证方式为 envKey 并提交
    const modeSelect = wrapper
      .findAllComponents(ElSelect)
      .find((item) => item.props('ariaLabel') === '选择新建 Profile 认证方式')!
    modeSelect.vm.$emit('update:modelValue', 'envKey')
    await flushPromises()

    await wrapper.get('form').trigger('submit')
    await flushPromises()

    const emitted = wrapper.emitted('submit')
    expect(emitted).toHaveLength(1)
    expect(emitted![0]![0]).toEqual({
      connectionId: 'conn-chatflows',
      baseUrlId: 'url-main',
      entries: [
        {
          profileName: 'manual-slot',
          apiKeyId: 'key-1',
          authMode: 'envKey',
          overwriteExisting: true,
        },
      ],
    })
    wrapper.unmount()
  })
})
