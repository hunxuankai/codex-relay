<script setup lang="ts">
import { ElCard, ElCheckbox, ElInput, ElOption, ElSelect, ElTag } from 'element-plus'
import type { ModelGroupChoice } from '../../types/modelGroups'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'

defineProps<{
  models: readonly string[]
  keys: readonly { id: string; name: string }[]
  draft: ModelGroupChoice
  busy: boolean
}>()
const emit = defineEmits<{ change: [draft: ModelGroupChoice] }>()
</script>

<template>
  <ElCard class="model-group-card" shadow="never">
    <header class="group-header">
      <h3>{{ models.length }} 个模型 · {{ keys.length }} 把 Key</h3>
      <ElTag size="small" effect="plain" type="info">共享此模型集合</ElTag>
    </header>

    <details class="models-disclosure">
      <summary>展开查看该组全部 {{ models.length }} 个模型</summary>
      <ul class="models-list">
        <li v-for="model in models" :key="model"><code class="mono">{{ model }}</code></li>
      </ul>
    </details>

    <div class="group-fields">
      <label class="group-field">
        <span>Profile 名称</span>
        <ElInput
          :model-value="draft.profileName"
          :disabled="busy"
          :aria-label="`分组 ${draft.groupId} 的 Profile 名称`"
          @update:model-value="emit('change', { ...draft, profileName: String($event), reuseExisting: false })"
        />
      </label>
      <label class="group-field">
        <span>使用 Key</span>
        <ElSelect
          :model-value="draft.keyId"
          :disabled="busy"
          aria-label="选择组内 Key"
          placeholder="请手动选择一把 Key"
          @update:model-value="emit('change', { ...draft, keyId: String($event) })"
        >
          <ElOption v-for="key in keys" :key="key.id" :value="key.id" :label="key.name" />
        </ElSelect>
      </label>
      <label class="group-field">
        <span>初始模型</span>
        <ElSelect
          :model-value="draft.model"
          filterable
          :disabled="busy"
          aria-label="选择分组模型"
          placeholder="从获取的列表选择"
          @update:model-value="emit('change', { ...draft, model: String($event) })"
        >
          <ElOption v-for="model in models" :key="model" :value="model" :label="model" />
        </ElSelect>
      </label>
      <label class="group-field">
        <span>认证方式</span>
        <ProfileAuthModeSelect
          :model-value="draft.authMode ?? 'bearerToken'"
          label="选择分组认证方式"
          :disabled="busy"
          @update:model-value="emit('change', { ...draft, authMode: $event })"
        />
      </label>
    </div>

    <ElCheckbox
      :model-value="draft.reuseExisting"
      :disabled="busy"
      @update:model-value="emit('change', { ...draft, reuseExisting: Boolean($event) })"
    >
      此名称是已有受管 Profile，应用时更新它
    </ElCheckbox>

    <p class="help">
      应用前不会修改配置；外部同名文件不会被覆盖。{{
        draft.authMode === 'envKey'
          ? '环境变量模式应用后需刷新终端环境。'
          : 'Token 模式写入 Profile TOML 及事务备份，原终端重启 Codex 即可。'
      }}
    </p>
  </ElCard>
</template>

<style scoped>
.model-group-card :deep(.el-card__body) {
  display: grid;
  gap: 0.6rem;
  padding: 0.85rem 0.95rem;
}

.group-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.45rem;
}

h3,
p {
  margin: 0;
}

h3 {
  font-size: 0.94rem;
  font-weight: 650;
}

.models-disclosure {
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  padding: 0.45rem 0.65rem;
  background: var(--surface-muted);
  font-size: 0.8rem;
}

.models-disclosure summary {
  cursor: pointer;
  color: var(--text-secondary);
  font-weight: 600;
}

.models-list {
  display: flex;
  flex-wrap: wrap;
  gap: 0.3rem;
  max-height: 9rem;
  margin: 0.45rem 0 0;
  padding: 0;
  list-style: none;
  overflow: auto;
}

.models-list li code {
  display: inline-block;
  padding: 0.08rem 0.38rem;
  border-radius: 4px;
  border: 1px solid var(--border);
  background: var(--surface);
  font-size: 0.76rem;
}

.group-fields {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.6rem;
}

.group-field {
  display: grid;
  gap: 0.25rem;
  min-width: 0;
  font-size: 0.8rem;
  font-weight: 600;
  color: var(--text-secondary);
}

.help {
  color: var(--text-secondary);
  font-size: 0.78rem;
  line-height: 1.45;
}

@media (max-width: 640px) {
  .group-fields {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
