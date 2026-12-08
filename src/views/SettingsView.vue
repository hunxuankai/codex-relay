<script setup lang="ts">
import { computed, reactive, watch } from 'vue'
import { ElButton, ElCard, ElSwitch, ElTag } from 'element-plus'
import AppNotification from '../components/AppNotification.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ProxyDiscoveryDialog from '../components/ProxyDiscoveryDialog.vue'
import ProxySettingsPanel from '../components/ProxySettingsPanel.vue'
import UpdatePanel from '../components/UpdatePanel.vue'
import { useProxyDiscovery } from '../composables/useProxyDiscovery'
import { useSettings } from '../composables/useSettings'
import type { UpdaterController } from '../composables/useUpdater'

defineProps<{ updater: UpdaterController }>()

const settingsState = useSettings()
const proxyDiscovery = useProxyDiscovery()
const draft = reactive({
  trayOnlyOnAutostart: true,
  closeToTray: true,
  showWindowOnManualStart: true,
  networkProxy: { enabled: false, url: '' },
})

function syncDraftFromSaved() {
  const settings = settingsState.settings.value
  if (!settings) return
  draft.trayOnlyOnAutostart = settings.trayOnlyOnAutostart
  draft.closeToTray = settings.closeToTray
  draft.showWindowOnManualStart = settings.showWindowOnManualStart
  draft.networkProxy = { ...settings.networkProxy }
}

watch(settingsState.settings, syncDraftFromSaved, { immediate: true })

const hasUnsavedChanges = computed(() => {
  const saved = settingsState.settings.value
  if (!saved) return false
  return (
    draft.trayOnlyOnAutostart !== saved.trayOnlyOnAutostart ||
    draft.closeToTray !== saved.closeToTray ||
    draft.showWindowOnManualStart !== saved.showWindowOnManualStart ||
    draft.networkProxy.enabled !== saved.networkProxy.enabled ||
    draft.networkProxy.url.trim() !== saved.networkProxy.url.trim()
  )
})

function toggleAutostart(value: boolean | string | number) {
  settingsState.setAutostart(Boolean(value))
}

function save() {
  const current = settingsState.settings.value
  if (!current) return
  settingsState.save({
    ...current,
    trayOnlyOnAutostart: draft.trayOnlyOnAutostart,
    closeToTray: draft.closeToTray,
    showWindowOnManualStart: draft.showWindowOnManualStart,
    networkProxy: { ...draft.networkProxy },
  })
}

function testProxy() {
  const proxy = draft.networkProxy.url.trim()
  if (proxy) void proxyDiscovery.testCurrentProxy(proxy)
}

async function applyDetectedProxy() {
  const current = settingsState.settings.value
  const proxy = proxyDiscovery.selectedProxy.value
  if (!current || !proxy) return
  await settingsState.save({
    ...current,
    networkProxy: { enabled: true, url: proxy },
  })
  if (!settingsState.error.value) {
    draft.networkProxy = { enabled: true, url: proxy }
    proxyDiscovery.closeResults()
  }
}
</script>

<template>
  <main class="settings-view">
    <header class="view-header">
      <div class="header-copy">
        <div class="title-row">
          <h1>设置与更新</h1>
          <ElTag v-if="hasUnsavedChanges" type="warning" effect="plain" size="small" round>
            有未保存更改
          </ElTag>
        </div>
        <p class="view-subtitle">管理 Windows 开机启动、应用网络代理、窗口托盘行为及软件更新。</p>
      </div>
      <ElButton
        size="small"
        native-type="button"
        :loading="settingsState.loading.value"
        :disabled="settingsState.loading.value"
        @click="settingsState.refresh"
      >
        刷新状态
      </ElButton>
    </header>

    <AppNotification :message="settingsState.successMessage.value" level="success" />
    <AppNotification :message="settingsState.error.value?.message ?? null" level="error" />
    <AppNotification :message="proxyDiscovery.message.value" level="success" />
    <AppNotification :message="proxyDiscovery.error.value?.message ?? null" level="error" />

    <p v-if="settingsState.loading.value && !settingsState.settings.value" class="loading-text" role="status">
      正在加载设置…
    </p>

    <form v-else-if="settingsState.settings.value" class="settings-form" @submit.prevent="save">
      <div class="settings-grid">
        <ElCard class="settings-section" shadow="never">
          <h2>开机启动</h2>
          <label class="setting-row">
            <span>
              <strong>登录 Windows 后自动启动</strong>
              <small>
                Windows 实际状态：{{ settingsState.autostart.value?.actualEnabled ? '已启用' : '未启用' }}（即时生效）
              </small>
            </span>
            <ElSwitch
              aria-label="登录 Windows 后自动启动"
              :model-value="settingsState.autostart.value?.actualEnabled ?? false"
              :disabled="settingsState.busy.value"
              @change="toggleAutostart"
            />
          </label>
          <p v-if="settingsState.autostart.value && !settingsState.autostart.value.isConsistent" class="warning" role="status">
            设置与 Windows 实际状态不一致，请重新切换或刷新后重试。
          </p>
        </ElCard>

        <ElCard class="settings-section" shadow="never">
          <h2>窗口与托盘</h2>
          <label class="setting-row">
            <span>
              <strong>开机自动启动时仅显示托盘</strong>
              <small>后台驻留系统托盘，不弹出主窗口。</small>
            </span>
            <ElSwitch
              v-model="draft.trayOnlyOnAutostart"
              name="tray-only-on-autostart"
              aria-label="开机自动启动时仅显示托盘"
            />
          </label>
          <label class="setting-row">
            <span>
              <strong>关闭窗口时隐藏到托盘</strong>
              <small>点击右上角关闭仅隐藏窗口；彻底退出请使用托盘菜单“退出”。</small>
            </span>
            <ElSwitch v-model="draft.closeToTray" name="close-to-tray" aria-label="关闭窗口时隐藏到托盘" />
          </label>
          <label class="setting-row">
            <span>
              <strong>手动启动时显示主窗口</strong>
              <small>从开始菜单或桌面快捷方式打开时直接呈现主界面。</small>
            </span>
            <ElSwitch
              v-model="draft.showWindowOnManualStart"
              name="show-window-on-manual-start"
              aria-label="手动启动时显示主窗口"
            />
          </label>
        </ElCard>
      </div>

      <ProxySettingsPanel
        v-model="draft.networkProxy"
        :busy="settingsState.busy.value"
        :testing="proxyDiscovery.testing.value"
        :discovering="proxyDiscovery.discovering.value"
        @test="testProxy"
        @discover="proxyDiscovery.requestDiscovery"
      />

      <div class="settings-actions">
        <ElButton
          type="primary"
          native-type="submit"
          :loading="settingsState.busy.value"
          :disabled="settingsState.busy.value"
        >
          保存设置
        </ElButton>
        <ElButton
          v-if="hasUnsavedChanges"
          native-type="button"
          :disabled="settingsState.busy.value"
          @click="syncDraftFromSaved"
        >
          还原更改
        </ElButton>
        <ElButton native-type="button" :disabled="settingsState.busy.value" @click="settingsState.openDirectory">
          打开 Codex 配置目录
        </ElButton>
      </div>
    </form>

    <UpdatePanel :updater="updater" />

    <ConfirmDialog
      :open="proxyDiscovery.confirmationOpen.value"
      title="检测本机代理"
      message="将并行检测 127.0.0.1 上的六个常用 HTTP 代理端口，并通过每个候选访问 GitHub 更新源。检测会产生少量网络请求，确认前不会修改设置。"
      confirm-label="开始检测"
      tone="neutral"
      @confirm="proxyDiscovery.confirmDiscovery"
      @cancel="proxyDiscovery.cancelDiscovery"
    />
    <ProxyDiscoveryDialog
      :open="proxyDiscovery.resultsOpen.value"
      :candidates="proxyDiscovery.availableProxies.value"
      :selected="proxyDiscovery.selectedProxy.value"
      :busy="settingsState.busy.value"
      @select="proxyDiscovery.selectProxy"
      @confirm="applyDetectedProxy"
      @cancel="proxyDiscovery.closeResults"
    />
  </main>
</template>

<style scoped>
.settings-view,
.settings-form,
.settings-grid {
  display: grid;
  align-content: start;
  gap: 0.75rem;
}

.settings-view {
  padding: 0.9rem 1.1rem;
  min-width: 0;
}

.settings-grid {
  grid-template-columns: repeat(auto-fit, minmax(21rem, 1fr));
}

.view-header,
.title-row,
.setting-row,
.settings-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.55rem 0.85rem;
}

.view-header {
  align-items: start;
}

.header-copy {
  display: grid;
  gap: 0.18rem;
  min-width: 0;
}

.view-header h1,
.view-subtitle,
.settings-section h2,
.warning,
.loading-text {
  margin: 0;
}

.view-header h1 {
  font-size: 1.2rem;
  font-weight: 700;
}

.view-subtitle,
.loading-text {
  color: var(--text-secondary);
  font-size: 0.83rem;
}

.settings-section {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
}

.settings-section :deep(.el-card__body) {
  display: grid;
  align-content: start;
  gap: 0.7rem;
  padding: 0.85rem 0.95rem;
}

.settings-section h2 {
  font-size: 0.96rem;
  font-weight: 650;
}

.setting-row {
  flex-wrap: nowrap;
}

.setting-row span {
  display: grid;
  gap: 0.15rem;
  min-width: 0;
}

.setting-row strong {
  font-size: 0.86rem;
  font-weight: 600;
}

.setting-row small {
  color: var(--text-secondary);
  font-size: 0.78rem;
}

.warning {
  padding: 0.45rem 0.65rem;
  border-radius: var(--radius-sm);
  border: 1px solid var(--warning-border);
  background: var(--warning-soft);
  color: var(--warning);
  font-size: 0.8rem;
}

.settings-actions {
  justify-content: flex-start;
}

@media (max-width: 620px) {
  .settings-grid {
    grid-template-columns: 1fr;
  }
}
</style>
