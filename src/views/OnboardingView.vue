<script setup lang="ts">
import { shallowRef } from 'vue'
import { ElButton, ElCard } from 'element-plus'
import appIcon from '../assets/app-icon.svg'
import AppNotification from '../components/AppNotification.vue'
import ImportCurrentApiKeyDialog from '../components/ImportCurrentApiKeyDialog.vue'

defineProps<{
  busy: boolean
  currentProviderName: string | null
  canImportCurrentKey: boolean
  successMessage: string | null
  errorMessage: string | null
}>()

const emit = defineEmits<{
  openDirectory: []
  addProvider: []
  openCliProfiles: []
  later: []
  exit: []
  importCurrentKey: [name: string]
}>()

const confirmImport = shallowRef(false)

function importCurrentKey(name: string) {
  confirmImport.value = false
  emit('importCurrentKey', name)
}
</script>

<template>
  <main class="onboarding-view">
    <ElCard class="onboarding-card" shadow="always" aria-label="首次设置">
      <header class="onboarding-brand">
        <img class="onboarding-logo" :src="appIcon" alt="" />
        <div>
          <p class="eyebrow">Codex Relay</p>
          <h1>首次设置</h1>
        </div>
      </header>

      <p class="onboarding-lead">
        尚未检测到可用的默认全局 Provider。你可以现在建立第一份配置，也可以直接管理已有的 CLI Profiles。
      </p>

      <section class="concept-strip" aria-label="核心概念速览">
        <div class="concept-item">
          <strong>1. 连接档案</strong>
          <span>集中保存多个共享地址与 API Key，修改一处自动同步全部引用。</span>
        </div>
        <div class="concept-item">
          <strong>2. 全局配置</strong>
          <span>管理默认 Codex Provider、模型、推理强度与 Fast 服务层。</span>
        </div>
        <div class="concept-item">
          <strong>3. CLI Profiles</strong>
          <span>维护独立 <code>codex -p</code> 入口与认证方式，互不干扰。</span>
        </div>
      </section>

      <AppNotification :message="successMessage" level="success" />
      <AppNotification :message="errorMessage" level="error" />

      <aside v-if="canImportCurrentKey && currentProviderName" class="import-callout">
        <p>检测到当前 Codex 配置中存在 API Key，是否将其保存到当前 Provider「{{ currentProviderName }}」？</p>
        <ElButton
          type="primary"
          size="small"
          native-type="button"
          aria-label="保存当前 auth.json 密钥"
          :disabled="busy"
          @click="confirmImport = true"
        >
          保存到当前 Provider
        </ElButton>
      </aside>

      <div class="onboarding-actions">
        <ElButton
          class="action-dir"
          native-type="button"
          data-onboarding-action
          aria-label="打开 Codex 配置目录"
          :disabled="busy"
          @click="emit('openDirectory')"
        >
          打开 Codex 配置目录
        </ElButton>
        <ElButton
          class="action-primary"
          type="primary"
          native-type="button"
          data-onboarding-action
          aria-label="新增第一个 Provider"
          :disabled="busy"
          @click="emit('addProvider')"
        >
          新增第一个 Provider
        </ElButton>
        <ElButton
          class="action-cli"
          native-type="button"
          data-onboarding-action
          aria-label="打开已有 CLI Profiles"
          :disabled="busy"
          @click="emit('openCliProfiles')"
        >
          打开已有 CLI Profiles
        </ElButton>
        <ElButton
          class="action-later"
          text
          native-type="button"
          data-onboarding-action
          aria-label="稍后设置"
          :disabled="busy"
          @click="emit('later')"
        >
          稍后设置
        </ElButton>
        <ElButton
          class="action-exit"
          type="danger"
          text
          native-type="button"
          data-onboarding-action
          aria-label="退出"
          :disabled="busy"
          @click="emit('exit')"
        >
          退出
        </ElButton>
      </div>
    </ElCard>

    <ImportCurrentApiKeyDialog
      :open="confirmImport"
      :provider-name="currentProviderName ?? ''"
      :busy="busy"
      @import="importCurrentKey"
      @close="confirmImport = false"
    />
  </main>
</template>

<style scoped>
.onboarding-view {
  display: grid;
  min-height: 100vh;
  place-items: center;
  padding: 1.25rem;
}

.onboarding-card {
  width: min(100%, 42rem);
  border: 1px solid var(--border);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: var(--shadow);
}

.onboarding-card :deep(.el-card__body) {
  display: grid;
  gap: 1rem;
  padding: 1.5rem 1.65rem;
}

.onboarding-brand {
  display: flex;
  align-items: center;
  gap: 0.75rem;
}

.onboarding-logo {
  width: 38px;
  height: 38px;
  border-radius: 9px;
}

.onboarding-card h1,
.onboarding-card p,
.eyebrow {
  margin: 0;
}

.eyebrow {
  color: var(--accent);
  font-size: 0.76rem;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.onboarding-card h1 {
  font-size: 1.3rem;
  font-weight: 700;
}

.onboarding-lead {
  color: var(--text-secondary);
  font-size: 0.9rem;
  line-height: 1.55;
}

.concept-strip {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0.6rem;
}

.concept-item {
  display: grid;
  gap: 0.25rem;
  padding: 0.65rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
}

.concept-item strong {
  font-size: 0.84rem;
  color: var(--text-primary);
}

.concept-item span {
  font-size: 0.77rem;
  color: var(--text-secondary);
  line-height: 1.45;
}

.import-callout {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  border: 1px solid var(--warning-border);
  border-radius: var(--radius-md);
  padding: 0.7rem 0.85rem;
  background: var(--warning-soft);
  color: var(--warning);
  font-size: 0.85rem;
}

.onboarding-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.6rem;
  padding-top: 0.25rem;
}

.action-primary {
  grid-column: 1 / -1;
  order: -2;
}

.action-cli {
  order: -1;
}

.action-dir {
  order: 0;
}

.action-later {
  order: 1;
}

.action-exit {
  order: 2;
}

.onboarding-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

@media (max-width: 640px) {
  .concept-strip,
  .onboarding-actions {
    grid-template-columns: 1fr;
  }

  .action-primary {
    grid-column: auto;
  }
}
</style>
