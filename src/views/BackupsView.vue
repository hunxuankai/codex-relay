<script setup lang="ts">
import { computed, shallowRef } from 'vue'
import { ElButton, ElEmpty, ElSkeleton } from 'element-plus'
import AppNotification from '../components/AppNotification.vue'
import BackupCard from '../components/BackupCard.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import UnavailableBackupList from '../components/UnavailableBackupList.vue'
import { useBackups } from '../composables/useBackups'

const emit = defineEmits<{
  restored: []
}>()

const backupState = useBackups()
const restoreDirectoryName = shallowRef<string | null>(null)
const expandedDirectoryName = shallowRef<string | null>(null)

const selectedBackup = computed(
  () =>
    backupState.backups.value.find(
      (backup) => backup.directoryName === restoreDirectoryName.value,
    ) ?? null,
)
const restoreMessage = computed(() => {
  const transactionId = selectedBackup.value?.metadata.transactionId ?? ''
  const legacyNote = selectedBackup.value?.compatibility === 'legacyWithoutPreferences'
    ? '该旧版备份不包含命名地址、模型与推理偏好，恢复会回到旧版状态。'
    : ''
  return `确定恢复事务 ${transactionId} 吗？${legacyNote}恢复前会再次备份当前状态，完成后将刷新 Provider 与自检状态。`
})

async function confirmRestore() {
  const directoryName = restoreDirectoryName.value
  if (!directoryName) return
  restoreDirectoryName.value = null
  await backupState.restore(directoryName)
  if (!backupState.error.value && backupState.successMessage.value) emit('restored')
}

function toggleFiles(directoryName: string) {
  expandedDirectoryName.value = expandedDirectoryName.value === directoryName
    ? null
    : directoryName
}
</script>

<template>
  <main class="backups-view">
    <header class="view-header">
      <div class="header-copy">
        <div class="title-row">
          <h1>备份与恢复</h1>
          <span v-if="!backupState.loading.value" class="count-pill">
            {{ backupState.backups.value.length }} 份可用
          </span>
        </div>
        <p class="view-subtitle">
          每次受管配置写入前都会自动创建事务快照（最多保留最近 20 份）；恢复前也会再次备份当前状态。
        </p>
      </div>
      <ElButton
        size="small"
        native-type="button"
        :loading="backupState.loading.value"
        :disabled="backupState.loading.value"
        @click="backupState.refresh"
      >
        刷新列表
      </ElButton>
    </header>

    <AppNotification :message="backupState.successMessage.value" level="success" />
    <AppNotification :message="backupState.error.value?.message ?? null" level="error" />

    <ElSkeleton v-if="backupState.loading.value" :rows="3" animated aria-label="正在加载备份" />
    <ElEmpty
      v-else-if="backupState.backups.value.length === 0 && backupState.unavailableBackups.value.length === 0"
      description="暂无可恢复的事务备份。"
      :image-size="64"
    />
    <ul
      v-if="!backupState.loading.value && backupState.backups.value.length > 0"
      class="backup-list"
    >
      <BackupCard
        v-for="backup in backupState.backups.value"
        :key="backup.directoryName"
        :backup="backup"
        :expanded="expandedDirectoryName === backup.directoryName"
        :busy="backupState.busy.value"
        @toggle="toggleFiles"
        @open-file="backupState.openFile"
        @restore="restoreDirectoryName = $event"
      />
    </ul>

    <UnavailableBackupList
      v-if="!backupState.loading.value && backupState.unavailableBackups.value.length > 0"
      :backups="backupState.unavailableBackups.value"
      :busy="backupState.busy.value"
      @open-metadata="backupState.openFile($event, 'metadata.json')"
    />

    <ConfirmDialog
      :open="Boolean(restoreDirectoryName)"
      title="确认恢复备份"
      :message="restoreMessage"
      confirm-label="恢复"
      :busy="backupState.busy.value"
      @confirm="confirmRestore"
      @cancel="restoreDirectoryName = null"
    />
  </main>
</template>

<style scoped>
.backups-view,
.backup-list {
  display: grid;
  align-content: start;
  gap: 0.75rem;
}

.backups-view {
  padding: 0.9rem 1.1rem;
  min-width: 0;
}

.view-header,
.title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
}

.view-header {
  justify-content: space-between;
  align-items: start;
}

.header-copy {
  display: grid;
  gap: 0.2rem;
  min-width: 0;
}

.view-header h1,
.view-subtitle {
  margin: 0;
}

.view-header h1 {
  font-size: 1.2rem;
  font-weight: 700;
}

.view-subtitle {
  color: var(--text-secondary);
  font-size: 0.83rem;
}

.count-pill {
  padding: 0.08rem 0.5rem;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--surface);
  font-size: 0.76rem;
  color: var(--text-secondary);
}

.backup-list {
  margin: 0;
  padding: 0;
  list-style: none;
}

@media (max-width: 620px) {
  .view-header {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
