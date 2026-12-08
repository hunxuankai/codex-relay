<script setup lang="ts">
import { computed, useId } from 'vue'
import { ElButton, ElCard, ElProgress, ElTag } from 'element-plus'
import ConfirmDialog from './ConfirmDialog.vue'
import type { UpdaterController } from '../composables/useUpdater'
import { formatReleaseDate, renderReleaseNotes } from '../utils/updatePresentation'

const props = defineProps<{ updater: UpdaterController }>()
const titleId = useId()

const status = computed(() => props.updater.status.value)
const release = computed(() => props.updater.release.value)
const progress = computed(() => props.updater.progress.value)

const releaseDate = computed(() => {
  const value = release.value?.date
  return value ? formatReleaseDate(value) : null
})

const releaseNotes = computed(() => {
  const value = release.value?.notes
  return value ? renderReleaseNotes(value) : ''
})

const hasPercent = computed(
  () => progress.value?.totalBytes !== null && progress.value?.totalBytes !== undefined,
)
const roundedPercent = computed(() => Math.round(progress.value?.percent ?? 0))
</script>

<template>
  <ElCard class="update-panel" data-update-panel shadow="never" :aria-labelledby="titleId">
    <div class="update-header">
      <div class="update-heading">
        <h2 :id="titleId">应用更新</h2>
        <p class="version-text">
          当前版本：<span class="mono">{{ updater.currentVersion.value ?? '检查后显示' }}</span>
        </p>
      </div>
      <ElButton
        size="small"
        native-type="button"
        :loading="status === 'checking'"
        :disabled="['checking', 'downloading', 'launching'].includes(status)"
        @click="updater.check"
      >
        {{ status === 'checking' ? '正在检查…' : '检查更新' }}
      </ElButton>
    </div>

    <p v-if="status === 'upToDate'" class="status-ok" role="status">当前已是最新版本。</p>

    <div v-if="status === 'available' || status === 'confirming'" class="release-info">
      <div class="release-head">
        <strong>发现新版本 {{ release?.version }}</strong>
        <ElTag v-if="releaseDate" size="small" effect="plain" type="info">
          发布日期：{{ releaseDate }}
        </ElTag>
      </div>
      <section v-if="releaseNotes" class="release-notes" aria-label="版本更新说明">
        <!-- renderReleaseNotes() sanitizes the generated HTML before it reaches v-html. -->
        <div class="release-notes-content" v-html="releaseNotes"></div>
      </section>
      <div class="release-actions">
        <ElButton
          type="primary"
          native-type="button"
          :disabled="status === 'confirming'"
          @click="updater.requestInstall"
        >
          下载并安装
        </ElButton>
      </div>
    </div>

    <div v-if="status === 'downloading'" class="download-status" role="status" aria-live="polite">
      <ElProgress v-if="hasPercent" :percentage="roundedPercent" />
      <p class="download-caption">
        {{ hasPercent ? '正在下载并校验安装包签名…' : '正在下载更新…' }}
      </p>
    </div>

    <p v-if="status === 'launching'" class="status-info" role="status" aria-live="polite">
      正在启动安装器，应用即将退出…
    </p>
    <p v-if="status === 'error'" class="error-text" role="alert">
      {{ updater.error.value?.message }}
    </p>

    <ConfirmDialog
      :open="status === 'confirming'"
      title="下载并安装更新"
      message="下载并校验签名完成后应用将自动退出，系统级安装过程可能触发 Windows 管理员授权提示 (UAC)。不会删除你的 Codex 配置或备份，是否继续？"
      confirm-label="继续安装"
      tone="neutral"
      @confirm="updater.confirmInstall"
      @cancel="updater.cancelInstall"
    />
  </ElCard>
</template>

<style scoped>
.release-info,
.download-status {
  display: grid;
  gap: 0.65rem;
}

.update-panel {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
}

.update-panel :deep(.el-card__body) {
  display: grid;
  gap: 0.7rem;
  padding: 0.85rem 0.95rem;
}

.update-header,
.release-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem 0.85rem;
}

.update-heading {
  display: grid;
  gap: 0.15rem;
}

.update-header h2,
.update-header p,
.release-info p,
.download-status p,
.status-ok,
.status-info,
.error-text {
  margin: 0;
}

.update-header h2 {
  font-size: 0.96rem;
  font-weight: 650;
}

.version-text,
.download-caption {
  color: var(--text-secondary);
  font-size: 0.82rem;
}

.status-ok {
  color: var(--success);
  font-size: 0.84rem;
  font-weight: 500;
}

.status-info {
  color: var(--accent-strong);
  font-size: 0.84rem;
}

.release-notes {
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  padding: 0.65rem 0.8rem;
  background: var(--surface-muted);
}

.release-notes-content {
  min-width: 0;
  overflow-wrap: anywhere;
  color: var(--text-secondary);
  font-size: 0.83rem;
}

.release-notes-content :deep(p),
.release-notes-content :deep(ul),
.release-notes-content :deep(ol),
.release-notes-content :deep(blockquote),
.release-notes-content :deep(pre),
.release-notes-content :deep(table) {
  margin: 0 0 0.55rem;
}

.release-notes-content :deep(:last-child) {
  margin-bottom: 0;
}

.release-notes-content :deep(h1),
.release-notes-content :deep(h2),
.release-notes-content :deep(h3),
.release-notes-content :deep(h4),
.release-notes-content :deep(h5),
.release-notes-content :deep(h6) {
  margin: 0 0 0.45rem;
  color: var(--text-primary);
  font-size: 0.92rem;
}

.release-notes-content :deep(ul),
.release-notes-content :deep(ol) {
  padding-left: 1.25rem;
}

.release-notes-content :deep(code) {
  border-radius: 4px;
  padding: 0.08rem 0.28rem;
  background: var(--surface);
  font-family: var(--font-mono);
  font-size: 0.88em;
}

.release-notes-content :deep(a) {
  color: var(--accent-strong);
  overflow-wrap: anywhere;
}

.error-text {
  color: var(--danger);
  font-size: 0.84rem;
}

.update-panel :deep(.el-progress) {
  width: 100%;
}

@media (max-width: 620px) {
  .update-header {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
