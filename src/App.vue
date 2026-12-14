<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, shallowRef, watch } from 'vue'
import { ElConfigProvider } from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import AppNotification from './components/AppNotification.vue'
import AppNotificationCenter from './components/AppNotificationCenter.vue'
import AppSidebar, { type AppSection } from './components/AppSidebar.vue'
import AppStatusBar from './components/AppStatusBar.vue'
import HealthStatus from './components/HealthStatus.vue'
import SelfCheckErrorBanner from './components/SelfCheckErrorBanner.vue'
import UpdateAvailableBanner from './components/UpdateAvailableBanner.vue'
import { useHealth } from './composables/useHealth'
import { useImeEscapeGuard } from './composables/useImeEscapeGuard'
import { provideNotificationCenter } from './composables/useNotificationCenter'
import { useProviders } from './composables/useProviders'
import { useSettings } from './composables/useSettings'
import { useUpdater } from './composables/useUpdater'
import * as relay from './services/tauri'
import type { HealthCheckActionKind } from './types/health'
import AboutView from './views/AboutView.vue'
import BackupsView from './views/BackupsView.vue'
import CliProfilesView from './views/CliProfilesView.vue'
import ConnectionsView from './views/ConnectionsView.vue'
import OnboardingView from './views/OnboardingView.vue'
import ProvidersView from './views/ProvidersView.vue'
import SettingsView from './views/SettingsView.vue'

type AppMessage = { level: 'success' | 'error'; message: string }

useImeEscapeGuard()
provideNotificationCenter()

const providerState = useProviders()
const healthState = useHealth()
const settingsState = useSettings()
const updater = useUpdater({
  getProxy: () => {
    const proxy = settingsState.settings.value?.networkProxy
    return proxy?.enabled && proxy.url ? proxy.url : undefined
  },
})

const activeSection = shallowRef<AppSection>('global')
const pendingCliProfileConnectionId = shallowRef<string | null>(null)
const referenceLocation = shallowRef<{ scope: 'global' | 'cli'; target: string } | null>(null)
const healthCheckTarget = shallowRef<{ id: string } | null>(null)
const onboardingDismissed = shallowRef(false)
const startCreatingProvider = shallowRef(false)
const pendingFirstProvider = shallowRef(false)
const lastOperation = shallowRef<string | null>(null)
const appMessage = shallowRef<AppMessage | null>(null)
const appMessageId = shallowRef(0)
const appVersion = shallowRef<string | null>(null)

const configMissing = computed(() => {
  const check = healthState.report.value?.checks.find((item) => item.id === 'config-file')
  return Boolean(check && check.level !== 'normal')
})
const startupLoading = computed(
  () => providerState.loading.value || healthState.loading.value || settingsState.loading.value,
)
const showOnboarding = computed(() => {
  const settings = settingsState.settings.value
  if (startupLoading.value || !settings || onboardingDismissed.value) return false
  return !settings.firstRunCompleted &&
    (providerState.providers.value.length === 0 || configMissing.value)
})
const healthLevel = computed(() => healthState.report.value?.level ?? null)
const healthLabel = computed(() => {
  if (healthLevel.value === 'normal') return '正常'
  if (healthLevel.value === 'warning') return '警告'
  if (healthLevel.value === 'error') return '错误'
  return '检查中'
})
const selfCheckErrorCount = computed(
  () => healthState.report.value?.checks.filter((item) => item.level === 'error').length ?? 0,
)
const firstSelfCheckErrorId = computed(
  () => healthState.report.value?.checks.find((item) => item.level === 'error')?.id ?? null,
)
const operationText = computed(
  () =>
    lastOperation.value ??
    appMessage.value?.message ??
    providerState.successMessage.value ??
    settingsState.successMessage.value ??
    providerState.error.value?.message ??
    settingsState.error.value?.message ??
    healthState.error.value?.message ??
    '就绪',
)

async function completeOnboarding() {
  const settings = settingsState.settings.value
  if (!settings) return false
  await settingsState.save({ ...settings, firstRunCompleted: true })
  if (settingsState.error.value) return false
  onboardingDismissed.value = true
  return true
}

function showAppMessage(message: AppMessage) {
  appMessage.value = message
  appMessageId.value += 1
}

async function addFirstProvider() {
  onboardingDismissed.value = true
  pendingFirstProvider.value = true
  startCreatingProvider.value = true
  activeSection.value = 'global'
}

function openExistingCliProfiles() {
  onboardingDismissed.value = true
  selectSection('profiles')
}

async function configureLater() {
  if (!(await completeOnboarding())) return
  activeSection.value = 'global'
}

async function importCurrentKey(name: string) {
  const providerId = providerState.activeProvider.value?.id
  if (providerId) await providerState.importCurrentKey(providerId, name)
}

async function handleProviderCreated() {
  if (!pendingFirstProvider.value) return
  pendingFirstProvider.value = false
  startCreatingProvider.value = false
  await completeOnboarding()
}

function handleCreateCancelled() {
  if (!pendingFirstProvider.value) return
  pendingFirstProvider.value = false
  startCreatingProvider.value = false
  onboardingDismissed.value = false
}

async function exitApplication() {
  try {
    await relay.exitApplication()
  } catch {
    showAppMessage({ level: 'error', message: '无法退出应用，请使用托盘菜单中的“退出”。' })
  }
}

async function handleBackupRestored() {
  const [providersRefreshed] = await Promise.all([
    providerState.refresh(),
    healthState.runExtended(),
  ])
  if (providersRefreshed && !providerState.error.value && !healthState.error.value) {
    lastOperation.value = '配置备份已恢复，Provider 与自检状态已刷新。'
    return
  }
  const message = '配置备份已恢复，但状态刷新未完全成功，请手动重新加载。'
  showAppMessage({ level: 'error', message })
  lastOperation.value = message
}

function selectSection(section: AppSection) {
  referenceLocation.value = null
  activeSection.value = section
  healthCheckTarget.value = null
  if (section !== 'global') startCreatingProvider.value = false
  if (section !== 'profiles') pendingCliProfileConnectionId.value = null
}

function openCliProfileCreator(connectionId: string) {
  pendingCliProfileConnectionId.value = connectionId
  selectSection('profiles')
}

function locateReference(scope: 'global' | 'cli', target: string) {
  selectSection(scope === 'global' ? 'global' : 'profiles')
  referenceLocation.value = { scope, target }
}

function openSelfCheckErrorDetails() {
  const id = firstSelfCheckErrorId.value
  if (!id) return
  selectSection('health')
  healthCheckTarget.value = { id }
}

async function handleHealthCheckAction(kind: HealthCheckActionKind) {
  switch (kind) {
    case 'open-global-config':
      selectSection('global')
      return
    case 'open-backups':
      selectSection('backups')
      return
    case 'open-settings':
      selectSection('settings')
      return
    case 'open-config-directory':
      await settingsState.openDirectory()
      return
    case 'acknowledge-external-modification':
      await healthState.acknowledgeBaseline()
      if (!healthState.error.value) {
        lastOperation.value = '已确认当前配置并更新自检基线。'
      }
      return
  }
}

let startupUpdateCheckStarted = false
const stopStartupUpdateWatch = watch(
  settingsState.loading,
  (loading) => {
    if (loading || startupUpdateCheckStarted) return
    startupUpdateCheckStarted = true
    void updater.checkSilently()
  },
  { immediate: true },
)

let stopNotification: (() => void) | undefined
let updateCheckTimer: ReturnType<typeof setInterval> | undefined
onMounted(async () => {
  updateCheckTimer = setInterval(() => {
    void updater.checkSilently()
  }, 60 * 60 * 1000)
  await nextTick()
  const versionPromise = relay.getCurrentVersion().then((version) => {
    appVersion.value = version
  }).catch(() => undefined)
  await Promise.all([healthState.runExtended(), versionPromise])
  try {
    stopNotification = await relay.onAppNotification((notification) => {
      showAppMessage(notification)
      lastOperation.value = notification.message
    })
  } catch {
    showAppMessage({ level: 'error', message: '无法监听应用通知。' })
  }
})

onUnmounted(() => {
  stopStartupUpdateWatch()
  if (updateCheckTimer !== undefined) clearInterval(updateCheckTimer)
  stopNotification?.()
})
</script>

<template>
  <ElConfigProvider :locale="zhCn" size="default" :z-index="3000">
    <div v-if="startupLoading" class="startup-screen" aria-live="polite">
      <strong class="startup-title">Codex Relay</strong>
      <span class="startup-subtitle">正在读取本机配置与自检状态…</span>
    </div>

    <OnboardingView
      v-else-if="showOnboarding"
      :busy="providerState.busy?.value || settingsState.busy.value"
      :current-provider-name="providerState.activeProvider.value?.name ?? null"
      :can-import-current-key="providerState.currentAuthImportAvailable.value"
      :success-message="providerState.successMessage.value"
      :error-message="providerState.error.value?.message ?? settingsState.error.value?.message ?? null"
      @open-directory="settingsState.openDirectory"
      @add-provider="addFirstProvider"
      @open-cli-profiles="openExistingCliProfiles"
      @later="configureLater"
      @exit="exitApplication"
      @import-current-key="importCurrentKey"
    />

    <div v-else class="app-shell">
      <div class="app-body">
        <AppSidebar
          :active-section="activeSection"
          :app-version="appVersion"
          :active-provider-name="providerState.activeProvider.value?.name ?? null"
          :health-level="healthLevel"
          :self-check-error-count="selfCheckErrorCount"
          :update-version="updater.release.value?.version ?? null"
          @select="selectSection"
        />

        <div class="workspace-column">
          <div class="banner-stack">
            <UpdateAvailableBanner
              v-if="updater.release.value"
              class="update-available-banner-slot"
              :version="updater.release.value.version"
              @view-update="selectSection('settings')"
            />
            <SelfCheckErrorBanner
              v-if="selfCheckErrorCount > 0"
              class="self-check-error-banner-slot"
              :error-count="selfCheckErrorCount"
              @view-details="openSelfCheckErrorDetails"
            />
          </div>

          <section class="app-content">
            <ProvidersView
              v-if="activeSection === 'global'"
              :key="startCreatingProvider ? 'providers-create' : 'providers-list'"
              :start-creating="startCreatingProvider"
              :initial-provider-id="referenceLocation?.scope === 'global' ? referenceLocation.target : null"
              :network-proxy-enabled="settingsState.settings.value?.networkProxy.enabled ?? false"
              @provider-created="handleProviderCreated"
              @create-cancelled="handleCreateCancelled"
            />
            <ConnectionsView
              v-else-if="activeSection === 'connections'"
              @create-cli-profiles="openCliProfileCreator"
              @locate-reference="locateReference"
            />
            <CliProfilesView
              v-else-if="activeSection === 'profiles'"
              :initial-create-connection-id="pendingCliProfileConnectionId"
              :focus-profile-name="referenceLocation?.scope === 'cli' ? referenceLocation.target : null"
              :network-proxy-enabled="settingsState.settings.value?.networkProxy.enabled ?? false"
              @consumed-create-connection="pendingCliProfileConnectionId = null"
            />
            <HealthStatus
              v-else-if="activeSection === 'health'"
              class="health-view"
              :report="healthState.report.value"
              :loading="healthState.loading.value"
              :busy="healthState.busy.value"
              :error-message="healthState.error.value?.message ?? null"
              :target-check="healthCheckTarget"
              @rerun="healthState.runExtended"
              @open-providers="selectSection('global')"
              @action="handleHealthCheckAction"
            />
            <BackupsView v-else-if="activeSection === 'backups'" @restored="handleBackupRestored" />
            <SettingsView v-else-if="activeSection === 'settings'" :updater="updater" />
            <AboutView
              v-else
              :app-version="appVersion"
              :config-directory="healthState.report.value?.configDirectory ?? null"
              @open-directory="settingsState.openDirectory"
            />
          </section>
        </div>
      </div>

      <AppStatusBar
        :config-directory="healthState.report.value?.configDirectory ?? null"
        :active-provider-name="providerState.activeProvider.value?.name ?? null"
        :operation-text="operationText"
        :health-level="healthLevel"
        :health-label="healthLabel"
        @open-directory="settingsState.openDirectory"
        @open-health="selectSection('health')"
      />
    </div>

    <AppNotification
      :message="appMessage?.message ?? null"
      :level="appMessage?.level ?? 'success'"
      :message-id="appMessageId"
    />
    <AppNotificationCenter :has-status-bar="!startupLoading && !showOnboarding" />
  </ElConfigProvider>
</template>

<style scoped>
.startup-screen {
  display: grid;
  min-height: 100vh;
  place-content: center;
  gap: 0.45rem;
  text-align: center;
}

.startup-title {
  font-size: 1.2rem;
  font-weight: 700;
  color: var(--text-primary);
}

.startup-subtitle {
  font-size: 0.88rem;
  color: var(--text-secondary);
}

.app-shell {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  height: 100dvh;
  min-height: 100vh;
  overflow: hidden;
}

.app-body {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  min-width: 0;
  min-height: 0;
}

.workspace-column {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  min-width: 0;
  min-height: 0;
}

.banner-stack {
  display: grid;
  min-width: 0;
}

.app-content {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
}

.app-content > * {
  flex: 0 0 auto;
}

.app-content > .providers-view {
  flex: 1 1 auto;
  min-height: 0;
}

.health-view {
  padding: 1rem 1.25rem;
}

@media (max-width: 640px) {
  .app-shell {
    height: auto;
    overflow: visible;
  }

  .app-body {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
  }

  .app-content {
    overflow: visible;
  }
}
</style>
