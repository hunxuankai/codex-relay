import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import AboutView from './AboutView.vue'

describe('AboutView', () => {
  it('documents CLI Profiles without conflating their environment keys with default credentials', () => {
    const wrapper = mount(AboutView, { props: { appVersion: '0.5.3', configDirectory: null } })
    expect(wrapper.text()).toContain('CLI Profiles')
    expect(wrapper.text()).toContain('保留原生 codex -p 命令')
    expect(wrapper.text()).toContain('关联连接档案')
    expect(wrapper.text()).toContain('每个 Profile 独立运行')
    expect(wrapper.text()).toContain('Profile 自身或继承的默认模型')
    expect(wrapper.text()).toContain('复制本次启动用的')
    expect(wrapper.text()).toContain('旧版模型组快照仅为兼容保留，不再展示或应用')
    expect(wrapper.text()).not.toContain('每组保存一个启动 Profile')
    expect(wrapper.text()).toContain('保存档案中地址或 Key 的新值，会同步所有明确引用')
    expect(wrapper.text()).toContain('全局配置继续使用内置模型目录')
    expect(wrapper.text()).toContain('已运行的 Codex 不会热更新')
    expect(wrapper.text()).toContain('刷新只读取状态')
    expect(wrapper.text()).toContain('缺失记录可单独清理')
    expect(wrapper.text()).toContain('核对差异后重新关联')
    expect(wrapper.text()).toContain('experimental_bearer_token')
    expect(wrapper.text()).toContain('新建默认配置内 Token')
    expect(wrapper.text()).toContain('在原终端重新启动 Codex')
    expect(wrapper.text()).toContain('也不会删除 CLI Profiles 使用的用户环境变量')
  })

  it('explains how Codex Relay works and what it modifies', async () => {
    const wrapper = mount(AboutView, {
      props: {
        appVersion: '0.1.2',
        configDirectory: 'C:\\safe-test\\codex',
      },
    })

    expect(wrapper.get('[aria-label="关于 Codex Relay"]').text()).toContain('关于 Codex Relay')
    expect(wrapper.text()).toContain('当前版本：0.1.2')
    expect(wrapper.text()).toContain('C:\\safe-test\\codex')
    expect(wrapper.text()).toContain('工作原理')
    expect(wrapper.text()).toContain('config.toml')
    expect(wrapper.text()).toContain('model_providers')
    expect(wrapper.text()).toContain('model_provider')
    expect(wrapper.text()).toContain('model_reasoning_effort')
    expect(wrapper.text()).toContain('cli_auth_credentials_store')
    expect(wrapper.text()).toContain('auth.json')
    expect(wrapper.text()).toContain('providers.json')
    expect(wrapper.text()).toContain('provider-preferences.json')
    expect(wrapper.text()).toContain('每个 Provider 的 Fast 偏好')
    expect(wrapper.text()).toContain('service_tier = "fast"')
    expect(wrapper.text()).toContain('features.fast_mode = true')
    expect(wrapper.text()).toContain('关闭 Fast 只移除 service_tier')
    expect(wrapper.text()).toContain('当前模型不支持 Fast')
    expect(wrapper.text()).toContain('可能产生额外费用')
    expect(wrapper.text()).toContain('多个命名 Base URL')
    expect(wrapper.text()).toContain('多个命名 API Key')
    expect(wrapper.text()).toContain('持久化 Provider 列表顺序')
    expect(wrapper.text()).toContain('独立切换')
    expect(wrapper.text()).toContain('打开管理器后默认明文显示')
    expect(wrapper.text()).toContain('settings.json')
    expect(wrapper.text()).toContain('transaction.json')
    expect(wrapper.text()).toContain('Windows 记事本打开所选文件')
    expect(wrapper.text()).toContain('明文')
    expect(wrapper.text()).toContain('启动时及运行期间每小时自动检查一次更新')
    expect(wrapper.text()).toContain('自动下载或安装')
    expect(wrapper.text()).toContain('已安装版本升级会沿用原安装目录')
    expect(wrapper.text()).toContain('点击已关联 Profile 的“获取模型列表”时才访问 Provider 模型网络')
    expect(wrapper.text()).toContain('相同连接地址和 Key 的入口共享候选')
    expect(wrapper.text()).toContain('继承模型可另存为候选或应用到当前 Profile')
    expect(wrapper.text()).toContain('复制不会启动 Codex 或修改 Profile')
    expect(wrapper.text()).toContain('API 可用性测试')
    expect(wrapper.text()).toContain('无工具、非流式、最多 16 个输出 token')
    expect(wrapper.text()).toContain('点击 API 测试后详情弹窗立即打开')
    expect(wrapper.text()).toContain('测试过程中分别显示 loading')
    expect(wrapper.text()).toContain('点击遮罩或关闭按钮关闭')
    expect(wrapper.text()).toContain('不显示 Header、API Key 或代理地址')
    expect(wrapper.text()).toContain('Codex 兼容性测试')
    expect(wrapper.text()).toContain('不按固定版本号限制')
    expect(wrapper.text()).toContain('检测版本与结束阶段')
    expect(wrapper.text()).toContain('一次正常 Codex 回合')
    expect(wrapper.text()).toContain('不会修改当前 config.toml 或 auth.json')
    expect(wrapper.text()).toContain('测试结果只保存在本次会话内')
    expect(wrapper.text()).toContain('卸载')
    expect(wrapper.text()).not.toContain('从界面清空密钥')

    await wrapper.get('[aria-label="打开当前 Codex 配置目录"]').trigger('click')

    expect(wrapper.emitted('openDirectory')).toHaveLength(1)
  })

  it('describes Provider switching without advertising removed actions or overstating secret handling', () => {
    const text = mount(AboutView, {
      props: {
        appVersion: '0.3.0',
        configDirectory: 'C:\\safe-test\\codex',
      },
    }).text()

    expect(text).toContain('切换 Provider 时，将其预选地址、密钥、模型、推理强度和 Fast 偏好同步')
    expect(text).not.toContain('仅应用连接')
    expect(text).not.toContain('恢复自身连接')
    expect(text).not.toContain('自动验证 API Key')
    expect(text).not.toContain('加密 API Key')
  })
})
