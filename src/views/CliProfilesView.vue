<script setup lang="ts">
import { computed, onMounted, shallowRef } from 'vue'
import { ElAlert, ElButton, ElEmpty, ElSegmented } from 'element-plus'
import AppNotification from '../components/AppNotification.vue'
import CliProfileList from '../components/CliProfileList.vue'
import ProfileKeyDialog from '../components/ProfileKeyDialog.vue'
import ConnectionBindingPanel from '../components/connections/ConnectionBindingPanel.vue'
import ModelDiscoveryPanel from '../components/connections/ModelDiscoveryPanel.vue'
import { useCliProfiles } from '../composables/useCliProfiles'
import { useConnections } from '../composables/useConnections'

type CliTab = 'profiles' | 'discovery'

const {
  inventory,
  edit,
  loading,
  busy,
  saving,
  readError,
  actionError,
  success,
  refresh,
  prepare,
  cancel,
  save,
  applyProviderKey,
  keepCurrentKey,
  changeAuthMode,
  copy,
  openWindowsSettings,
} = useCliProfiles()

withDefaults(defineProps<{ networkProxyEnabled?: boolean }>(), { networkProxyEnabled: false })

const connections = useConnections()
const activeTab = shallowRef<CliTab>('profiles')
const profileCount = computed(() => inventory.value?.profiles.length ?? 0)
const tabOptions = computed(() => [
  { label: `已配置 Profiles (${profileCount.value})`, value: 'profiles' },
  { label: '模型发现与批量分组', value: 'discovery' },
])

function refreshAll() {
  void refresh()
  void connections.refresh()
}

onMounted(refreshAll)
</script>

<template>
  <main class="cli-profiles-view" aria-label="CLI Profiles">
    <header class="profiles-page-header">
      <div class="header-copy">
        <h1>CLI Profiles</h1>
        <p>管理独立 <code>*.config.toml</code> 启动配置、认证方式与模型分组，不影响全局配置。</p>
      </div>
      <div class="profiles-page-actions">
        <ElButton size="small" native-type="button" aria-label="打开 Windows 环境变量" @click="openWindowsSettings">
          Windows 环境变量
        </ElButton>
        <ElButton size="small" native-type="button" :loading="loading" :disabled="busy" @click="refreshAll">
          刷新
        </ElButton>
      </div>
    </header>

    <div class="toolbar-row">
      <ElSegmented
        v-model="activeTab"
        :options="tabOptions"
        aria-label="CLI Profiles 工作区切换"
      />
      <div v-if="inventory" class="profile-location" :title="`扫描目录：${inventory.codexHome}`">
        <span class="loc-label">目录</span>
        <code class="mono loc-path">{{ inventory.codexHome }}</code>
      </div>
    </div>

    <AppNotification :message="success?.message ?? null" :message-id="success?.id" level="success" />
    <AppNotification :message="actionError" level="error" />
    <AppNotification :message="readError" level="error" />

    <ElAlert
      v-if="inventory?.pendingWrite"
      title="有一次保存结果未确认，请核对 Windows 用户变量。Relay 不会自动还原旧值。"
      type="warning"
      :closable="false"
      show-icon
    />

    <section v-if="activeTab === 'profiles'" class="tab-panel" aria-label="Profile 扫描结果" :aria-busy="loading">
      <p class="profile-help">
        独立文件适用于 Codex CLI 0.134.0+，终端需使用同一 <code>CODEX_HOME</code>。配置内 Token 修改后在原终端重启 Codex 生效；环境变量修改后需刷新终端环境。
      </p>

      <CliProfileList
        v-if="inventory?.profiles.length"
        :profiles="inventory.profiles"
        :edit-blocked="busy || Boolean(readError)"
        @copy="copy"
        @edit="prepare"
      >
        <template #connection="{ profile }">
          <ConnectionBindingPanel
            :target="profile.name"
            :auth-mode="profile.keyStatus?.authMode"
            :connections="connections"
            kind="cli"
            :disabled="busy"
            @saved="refresh"
          />
        </template>
      </CliProfileList>
      <p v-else-if="loading" class="loading-text" role="status">正在扫描配置目录…</p>
      <div v-else-if="inventory && !readError" class="empty-wrap">
        <ElEmpty description="未找到独立的 *.config.toml Profile 文件。" :image-size="64" />
        <ElButton type="primary" plain native-type="button" @click="activeTab = 'discovery'">
          从连接档案发现模型并生成 Profile
        </ElButton>
      </div>
    </section>

    <section v-else class="tab-panel" aria-label="模型发现与分组工作区">
      <ModelDiscoveryPanel
        :network-proxy-enabled="networkProxyEnabled"
        :existing-profile-names="inventory?.profiles.map((item) => item.name) ?? []"
        @applied="refreshAll"
        @refresh="refresh"
      />
    </section>

    <ProfileKeyDialog
      :edit="edit"
      :saving="saving"
      :save="save"
      :apply-provider-key="applyProviderKey"
      :keep-current-key="keepCurrentKey"
      @change-mode="changeAuthMode"
      @cancel="cancel"
    />
  </main>
</template>

<style scoped>
.cli-profiles-view {
  display: grid;
  align-content: start;
  min-width: 0;
  min-height: 0;
  gap: 0.7rem;
  padding: 0.9rem 1.1rem;
  overflow-y: auto;
}

.profiles-page-header,
.profiles-page-actions,
.toolbar-row,
.profile-location {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem 0.65rem;
}

.profiles-page-header,
.toolbar-row {
  justify-content: space-between;
}

.header-copy {
  display: grid;
  gap: 0.15rem;
  min-width: 0;
}

.profiles-page-header h1,
.profiles-page-header p,
.profile-help,
.loading-text {
  margin: 0;
}

.profiles-page-header h1 {
  font-size: 1.2rem;
  font-weight: 700;
}

.profiles-page-header p,
.profile-help,
.loading-text {
  color: var(--text-secondary);
  font-size: 0.82rem;
  overflow-wrap: anywhere;
}

.profile-location {
  max-width: 100%;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 0.3rem 0.6rem;
  background: var(--surface);
  font-size: 0.78rem;
  color: var(--text-secondary);
}

.loc-label {
  color: var(--text-tertiary);
  flex-shrink: 0;
}

.loc-path {
  color: var(--text-primary);
  max-width: 18rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tab-panel {
  display: grid;
  gap: 0.65rem;
  min-width: 0;
}

.empty-wrap {
  display: grid;
  justify-items: center;
  gap: 0.5rem;
  padding: 1rem;
  border: 1px dashed var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}
</style>
