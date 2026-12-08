<script setup lang="ts">
import { useId } from 'vue'
import { ElButton, ElTag } from 'element-plus'
import type { UnavailableBackup } from '../types/backup'

defineProps<{
  backups: readonly UnavailableBackup[]
  busy: boolean
}>()

const emit = defineEmits<{
  openMetadata: [directoryName: string]
}>()

const titleId = useId()
</script>

<template>
  <section class="unavailable-backups" :aria-labelledby="titleId">
    <div class="unavailable-heading">
      <div>
        <h2 :id="titleId">无法安全恢复的备份</h2>
        <p>这些备份已保留原状，当前版本不会擅自修改或删除它们。</p>
      </div>
      <ElTag type="warning" effect="plain" size="small">{{ backups.length }} 份</ElTag>
    </div>
    <ul class="unavailable-list">
      <li v-for="backup in backups" :key="backup.directoryName" class="unavailable-item">
        <div class="item-copy">
          <strong class="mono">{{ backup.directoryName }}</strong>
          <p>{{ backup.message }}</p>
        </div>
        <ElButton
          v-if="backup.canOpenMetadata"
          size="small"
          native-type="button"
          :aria-label="`打开不可用备份 ${backup.directoryName} 的元数据`"
          :loading="busy"
          :disabled="busy"
          @click="emit('openMetadata', backup.directoryName)"
        >
          打开元数据
        </ElButton>
        <span v-else class="metadata-unavailable">元数据文件不可用，无法打开。</span>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.unavailable-backups,
.unavailable-list {
  display: grid;
  gap: 0.65rem;
}

.unavailable-backups {
  border: 1px solid var(--warning-border);
  border-radius: var(--radius-lg);
  padding: 0.85rem 0.95rem;
  background: var(--warning-soft);
}

.unavailable-heading,
.unavailable-item {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.65rem;
}

.item-copy {
  display: grid;
  gap: 0.2rem;
  min-width: 0;
  flex: 1 1 16rem;
}

.item-copy strong {
  font-size: 0.84rem;
  overflow-wrap: anywhere;
  color: var(--text-primary);
}

.unavailable-heading h2,
.unavailable-heading p,
.unavailable-item p {
  margin: 0;
}

.unavailable-heading h2 {
  font-size: 0.95rem;
  color: var(--warning);
}

.unavailable-heading p,
.unavailable-item p,
.metadata-unavailable {
  font-size: 0.8rem;
  color: var(--text-secondary);
  line-height: 1.5;
}

.unavailable-list {
  margin: 0;
  padding: 0;
  list-style: none;
}

.unavailable-item {
  align-items: start;
  border-top: 1px solid var(--warning-border);
  padding-top: 0.65rem;
}

@media (max-width: 620px) {
  .unavailable-heading,
  .unavailable-item {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
