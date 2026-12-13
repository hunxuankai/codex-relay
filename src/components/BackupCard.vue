<script setup lang="ts">
import { computed } from 'vue'
import { ElButton, ElCard, ElTag } from 'element-plus'
import type { BackupFileName, BackupSummary } from '../types/backup'
import { formatBackupOperation, formatLocalDateTime } from '../utils/formatters'

const props = defineProps<{
  backup: BackupSummary
  expanded: boolean
  busy: boolean
}>()

const emit = defineEmits<{
  toggle: [directoryName: string]
  openFile: [directoryName: string, fileName: BackupFileName]
  restore: [directoryName: string]
}>()

const fileListId = computed(() => `backup-files-${encodeURIComponent(props.backup.directoryName)}`)
const operationLabel = computed(() => formatBackupOperation(props.backup.metadata.operation))
const formattedTime = computed(() => formatLocalDateTime(props.backup.metadata.createdAt))
</script>

<template>
  <li>
    <ElCard class="backup-card" shadow="never">
      <div class="backup-card-summary">
        <div class="backup-details">
          <div class="backup-title">
            <strong>{{ operationLabel }}</strong>
            <ElTag size="small" effect="plain" type="info">{{ formattedTime }}</ElTag>
            <ElTag
              v-if="backup.compatibility === 'legacyWithoutPreferences'"
              type="warning"
              effect="plain"
              size="small"
            >
              旧版备份
            </ElTag>
          </div>
          <div class="backup-meta">
            <span class="mono">{{ backup.metadata.transactionId }}</span>
            <span>操作：{{ backup.metadata.operation }}</span>
            <span>Provider：{{ backup.metadata.providerId ?? '无' }}</span>
            <span>版本：v{{ backup.metadata.appVersion }}</span>
            <span>{{ backup.files.length }} 个文件</span>
          </div>
        </div>
        <div class="backup-actions">
          <ElButton
            size="small"
            native-type="button"
            :aria-label="`${expanded ? '收起' : '查看'}备份文件 ${backup.metadata.transactionId}`"
            :aria-expanded="expanded"
            :aria-controls="fileListId"
            @click="emit('toggle', backup.directoryName)"
          >
            {{ expanded ? '收起文件' : '查看文件' }}
          </ElButton>
          <ElButton
            type="primary"
            size="small"
            native-type="button"
            :aria-label="`恢复备份 ${backup.metadata.transactionId}`"
            :loading="busy"
            :disabled="busy"
            @click="emit('restore', backup.directoryName)"
          >
            恢复
          </ElButton>
        </div>
      </div>

      <ul v-if="expanded" :id="fileListId" class="backup-files">
        <li v-for="fileName in backup.files" :key="fileName">
          <ElButton
            text
            size="small"
            native-type="button"
            class="backup-file-button"
            title="使用 Windows 记事本打开此备份文件"
            :aria-label="`打开备份文件 ${fileName}`"
            :disabled="busy"
            @click="emit('openFile', backup.directoryName, fileName)"
          >
            {{ fileName }}
          </ElButton>
        </li>
      </ul>
    </ElCard>
  </li>
</template>

<style scoped>
.backup-card {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.backup-card:hover {
  border-color: var(--border-strong);
  box-shadow: var(--shadow-card-hover);
}

.backup-card :deep(.el-card__body) {
  display: grid;
  gap: 0.7rem;
  padding: 0.85rem 0.95rem;
}

.backup-card-summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
}

.backup-details {
  display: grid;
  gap: 0.35rem;
  min-width: 0;
  flex: 1 1 18rem;
}

.backup-title,
.backup-meta,
.backup-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem 0.65rem;
}

.backup-title strong {
  font-size: 0.95rem;
  color: var(--text-primary);
}

.backup-meta {
  font-size: 0.79rem;
  color: var(--text-secondary);
}

.backup-actions {
  flex-shrink: 0;
  gap: 0.45rem;
}

.backup-files {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
  gap: 0.4rem;
  margin: 0;
  padding: 0.65rem 0 0;
  border-top: 1px solid var(--border-subtle);
  list-style: none;
}

.backup-file-button {
  width: 100%;
  justify-content: flex-start;
  padding-inline: 0.55rem;
  font-family: var(--font-mono);
}

@media (max-width: 620px) {
  .backup-card-summary {
    align-items: stretch;
    flex-direction: column;
  }

  .backup-files {
    grid-template-columns: 1fr;
  }
}
</style>
