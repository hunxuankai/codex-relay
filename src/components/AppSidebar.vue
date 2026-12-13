<script setup lang="ts">
import { computed } from 'vue'
import { ElButton } from 'element-plus'
import appIcon from '../assets/app-icon.svg'
import type { HealthLevel } from '../types/health'
import AppIcon, { type AppIconName } from './AppIcon.vue'

export type AppSection =
  | 'global'
  | 'connections'
  | 'profiles'
  | 'health'
  | 'backups'
  | 'settings'
  | 'about'

interface NavItem {
  id: AppSection
  label: string
  ariaLabel: string
  icon: AppIconName
  hint: string
}

const props = defineProps<{
  activeSection: AppSection
  appVersion: string | null
  activeProviderName: string | null
  healthLevel: HealthLevel | null
  selfCheckErrorCount: number
  updateVersion: string | null
}>()

const emit = defineEmits<{
  select: [section: AppSection]
}>()

const workspaceItems: readonly NavItem[] = [
  { id: 'global', label: '全局配置', ariaLabel: '打开全局配置', icon: 'global', hint: '默认 Codex Provider' },
  { id: 'connections', label: '连接档案', ariaLabel: '打开连接档案', icon: 'connections', hint: '共享地址、密钥池与关联核对' },
  { id: 'profiles', label: 'CLI Profiles', ariaLabel: '打开 CLI Profiles', icon: 'terminal', hint: '独立 Profile 与模型命令' },
]

const systemItems: readonly NavItem[] = [
  { id: 'health', label: '系统自检', ariaLabel: '打开自检', icon: 'health', hint: '本地配置与一致性检查' },
  { id: 'backups', label: '备份恢复', ariaLabel: '打开备份与恢复', icon: 'backups', hint: '事务快照与回滚' },
  { id: 'settings', label: '设置与更新', ariaLabel: '打开设置', icon: 'settings', hint: '代理、自启与版本更新' },
  { id: 'about', label: '关于', ariaLabel: '打开关于', icon: 'about', hint: '架构与安全说明' },
]

const versionLabel = computed(() => (props.appVersion ? `v${props.appVersion}` : null))
</script>

<template>
  <aside class="app-sidebar" aria-label="应用侧边栏">
    <header class="app-header">
      <img class="brand-logo" :src="appIcon" alt="" />
      <div class="brand-copy">
        <strong class="brand-name">Codex Relay</strong><span v-if="versionLabel" class="brand-version">{{ ` ${versionLabel}` }}</span>
      </div>
    </header>

    <nav class="app-nav" aria-label="主导航">
      <div class="nav-group">
        <p class="nav-group-title">配置工作台</p>
        <ElButton
          v-for="item in workspaceItems"
          :key="item.id"
          text
          native-type="button"
          class="nav-item"
          :title="`${item.label} · ${item.hint}`"
          :aria-label="item.ariaLabel"
          :aria-current="activeSection === item.id ? 'page' : undefined"
          @click="emit('select', item.id)"
        >
          <span class="nav-item-inner">
            <AppIcon :name="item.icon" :size="17" />
            <span class="nav-item-label">{{ item.label }}</span>
            <span
              v-if="item.id === 'global' && activeProviderName"
              class="nav-dot nav-dot--active"
              :title="`当前生效：${activeProviderName}`"
              aria-hidden="true"
            />
          </span>
        </ElButton>
      </div>

      <div class="nav-group">
        <p class="nav-group-title">诊断与维护</p>
        <ElButton
          v-for="item in systemItems"
          :key="item.id"
          text
          native-type="button"
          class="nav-item"
          :title="`${item.label} · ${item.hint}`"
          :aria-label="item.ariaLabel"
          :aria-current="activeSection === item.id ? 'page' : undefined"
          @click="emit('select', item.id)"
        >
          <span class="nav-item-inner">
            <AppIcon :name="item.icon" :size="17" />
            <span class="nav-item-label">{{ item.label }}</span>
            <span
              v-if="item.id === 'health' && selfCheckErrorCount > 0"
              class="nav-badge nav-badge--danger"
              :aria-label="`${selfCheckErrorCount} 个错误`"
            >
              {{ selfCheckErrorCount }}
            </span>
            <span
              v-else-if="item.id === 'health' && healthLevel === 'warning'"
              class="nav-dot nav-dot--warning"
              title="存在警告项"
              aria-hidden="true"
            />
            <span
              v-else-if="item.id === 'settings' && updateVersion"
              class="nav-badge nav-badge--accent"
              :title="`发现新版本 ${updateVersion}`"
            >
              新
            </span>
          </span>
        </ElButton>
      </div>
    </nav>
  </aside>
</template>

<style scoped>
.app-sidebar {
  display: flex;
  flex-direction: column;
  width: 184px;
  min-width: 184px;
  border-right: 1px solid var(--border);
  background: var(--sidebar-background);
  user-select: none;
}

.app-header {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  padding: 0.85rem 0.85rem 0.7rem;
  border-bottom: 1px solid var(--border-subtle);
}

.brand-logo {
  width: 26px;
  height: 26px;
  flex-shrink: 0;
  border-radius: 6px;
}

.brand-copy {
  display: flex;
  align-items: baseline;
  gap: 0.35rem;
  min-width: 0;
  flex-wrap: wrap;
}

.brand-name {
  font-size: 0.94rem;
  font-weight: 700;
  letter-spacing: -0.01em;
  color: var(--text-primary);
  white-space: nowrap;
}

.brand-version {
  font-family: var(--font-mono);
  font-size: 0.72rem;
  color: var(--text-tertiary);
}

.app-nav {
  display: flex;
  flex-direction: column;
  gap: 1rem;
  padding: 0.75rem 0.55rem;
  overflow-y: auto;
  flex: 1;
}

.nav-group {
  display: grid;
  gap: 0.2rem;
}

.nav-group-title {
  margin: 0 0 0.2rem;
  padding: 0 0.55rem;
  font-size: 0.72rem;
  font-weight: 600;
  letter-spacing: 0.04em;
  color: var(--text-tertiary);
}

.nav-item {
  width: 100%;
  justify-content: flex-start;
  padding: 0 0.6rem;
  border-radius: var(--radius-md);
}

.app-nav :deep(.el-button) {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: flex-start;
  border: 1px solid transparent;
  font-weight: 500;
  transition: background-color var(--transition-fast), border-color var(--transition-fast), color var(--transition-fast);
}

.app-nav :deep(.el-button:not([aria-current='page']):hover) {
  background: var(--surface-hover);
}

.app-nav :deep(.el-button > span) {
  display: inline-flex;
  align-items: center;
  width: 100%;
  min-width: 0;
}

.nav-item-inner {
  display: inline-flex;
  align-items: center;
  gap: 0.55rem;
  width: 100%;
  min-width: 0;
}

.nav-item-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.88rem;
}

.app-nav :deep(.el-button[aria-current='page']) {
  border-color: var(--accent-border);
  color: var(--accent-strong);
  background: var(--surface);
  font-weight: 600;
  box-shadow: var(--shadow-sm);
}

.app-nav :deep(.el-button[aria-current='page']::before) {
  content: '';
  position: absolute;
  left: 0;
  top: 7px;
  bottom: 7px;
  width: 3px;
  border-radius: 0 3px 3px 0;
  background: var(--accent);
}

.nav-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  margin-left: auto;
  flex-shrink: 0;
}

.nav-dot--active {
  background: var(--success);
}

.nav-dot--warning {
  background: var(--warning);
}

.nav-badge {
  margin-left: auto;
  flex-shrink: 0;
  padding: 0.05rem 0.4rem;
  border-radius: 999px;
  font-size: 0.7rem;
  font-weight: 700;
  line-height: 1.4;
}

.nav-badge--danger {
  color: var(--on-danger);
  background: var(--danger);
}

.nav-badge--accent {
  color: var(--accent-strong);
  background: var(--accent-soft);
  border: 1px solid var(--accent-border);
}

/* Compact icon rail for 640px-859px (including 720x520 minimum window) */
@media (max-width: 859px) and (min-width: 641px) {
  .app-sidebar {
    width: 60px;
    min-width: 60px;
  }

  .app-header {
    justify-content: center;
    padding: 0.75rem 0.5rem;
  }

  .brand-copy,
  .nav-group-title,
  .nav-item-label,
  .nav-dot {
    display: none;
  }

  .app-nav {
    align-items: center;
    padding: 0.65rem 0.4rem;
    gap: 0.85rem;
  }

  .nav-group {
    width: 100%;
    justify-items: center;
  }

  .nav-item {
    position: relative;
    width: 44px;
    justify-content: center;
    padding: 0;
  }

  .nav-item-inner {
    justify-content: center;
    gap: 0;
  }

  .nav-badge {
    position: absolute;
    top: 2px;
    right: 2px;
    padding: 0 0.28rem;
    font-size: 0.65rem;
  }
}

/* Top compact horizontal bar on narrow viewports (<= 640px) */
@media (max-width: 640px) {
  .app-sidebar {
    width: 100%;
    min-width: 0;
    border-right: 0;
    border-bottom: 1px solid var(--border);
  }

  .app-header {
    padding: 0.55rem 0.75rem;
  }

  .app-nav {
    flex-direction: row;
    align-items: center;
    gap: 0.35rem;
    padding: 0.45rem 0.65rem;
    overflow-x: auto;
    overflow-y: hidden;
  }

  .nav-group {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    flex-shrink: 0;
  }

  .nav-group-title {
    display: none;
  }

  .nav-item {
    width: auto;
    flex-shrink: 0;
    padding: 0 0.6rem;
  }

  .app-nav :deep(.el-button[aria-current='page']::before) {
    left: 8px;
    right: 8px;
    top: auto;
    bottom: 0;
    width: auto;
    height: 2.5px;
    border-radius: 3px 3px 0 0;
  }

  .nav-item-inner {
    width: auto;
  }
}
</style>
