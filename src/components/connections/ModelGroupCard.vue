<script setup lang="ts">
import { computed } from 'vue'
import { ElButton, ElCard, ElCheckbox, ElInput, ElOption, ElSelect, ElTag } from 'element-plus'
import type { ModelGroupChoice, ProfileNameStatus } from '../../types/modelGroups'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'

const props = withDefaults(
  defineProps<{
    models: readonly string[]
    keys: readonly { id: string; name: string }[]
    draft: ModelGroupChoice
    nameStatus?: ProfileNameStatus
    busy: boolean
  }>(),
  {
    nameStatus: () => ({ kind: 'new' }),
  },
)
const emit = defineEmits<{ change: [draft: ModelGroupChoice] }>()

const nameBadge = computed(() => {
  switch (props.nameStatus.kind) {
    case 'managed':
      return props.draft.reuseExisting
        ? { type: 'success' as const, label: '将更新已有受管 Profile' }
        : { type: 'warning' as const, label: '已有受管 Profile · 待确认更新' }
    case 'unmanaged':
      return { type: 'danger' as const, label: '目录已有同名文件 · 需改名' }
    case 'caseMismatch':
      return { type: 'warning' as const, label: '与已有分组大小写不同' }
    case 'duplicate':
      return { type: 'danger' as const, label: '本批次名称重复' }
    case 'invalid':
      return { type: 'danger' as const, label: '名称格式不合法' }
    case 'new':
      return { type: 'info' as const, label: '新建 Profile' }
    default:
      return null
  }
})
</script>

<template>
  <ElCard class="model-group-card" shadow="never">
    <header class="group-header">
      <h3>{{ models.length }} 个模型 · {{ keys.length }} 把 Key</h3>
      <div class="group-tags">
        <ElTag v-if="nameBadge" size="small" effect="plain" :type="nameBadge.type">
          {{ nameBadge.label }}
        </ElTag>
        <ElTag size="small" effect="plain" type="info">共享此模型集合</ElTag>
      </div>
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

    <div
      v-if="nameStatus.kind === 'managed'"
      class="name-notice"
      :class="draft.reuseExisting ? 'name-notice--confirmed' : 'name-notice--warning'"
    >
      <ElCheckbox
        :model-value="draft.reuseExisting"
        :disabled="busy"
        @update:model-value="emit('change', { ...draft, reuseExisting: Boolean($event) })"
      >
        确认更新已有受管 Profile「{{ draft.profileName }}」
      </ElCheckbox>
      <p class="notice-text">
        {{
          draft.reuseExisting
            ? `应用时将更新受管文件 ${draft.profileName}.config.toml。`
            : '此名称已是已应用的受管模型分组；请勾选上方确认更新，或修改为新的 Profile 名称。'
        }}
      </p>
    </div>

    <div v-else-if="nameStatus.kind === 'unmanaged'" class="name-notice name-notice--danger" role="alert">
      <p class="notice-text">
        配置目录中已存在 <code class="mono">{{ draft.profileName }}.config.toml</code>，但不属于模型分组受管配置，无法直接覆盖。请更换 Profile 名称（外部或手动创建的同名文件不会被覆盖）。
      </p>
    </div>

    <div v-else-if="nameStatus.kind === 'caseMismatch'" class="name-notice name-notice--warning" role="alert">
      <div class="notice-row">
        <p class="notice-text">
          已有受管分组「<code class="mono">{{ nameStatus.matchedName }}</code>」（区分大小写），请改用原名称并确认更新，或改用其他新名称。
        </p>
        <ElButton
          size="small"
          native-type="button"
          :disabled="busy"
          @click="emit('change', { ...draft, profileName: nameStatus.matchedName, reuseExisting: false })"
        >
          改用原名称「{{ nameStatus.matchedName }}」
        </ElButton>
      </div>
    </div>

    <div v-else-if="nameStatus.kind === 'duplicate'" class="name-notice name-notice--danger" role="alert">
      <p class="notice-text">
        与本批次其他分组的 Profile 名称重复，请修改为不同名称。
      </p>
    </div>

    <div v-else-if="nameStatus.kind === 'invalid'" class="name-notice name-notice--danger" role="alert">
      <p class="notice-text">
        Profile 名称仅支持英文字母、数字、<code>-</code> 和 <code>_</code>（不超过 240 个字符，不能含空格）。
      </p>
    </div>

    <p v-else-if="nameStatus.kind === 'new'" class="help">
      将新建独立文件 <code class="mono">{{ draft.profileName }}.config.toml</code>；应用前不会修改配置。{{
        draft.authMode === 'envKey'
          ? '环境变量模式应用后需刷新终端环境。'
          : 'Token 模式写入 Profile TOML 及事务备份，原终端重启 Codex 即可。'
      }}
    </p>

    <p v-if="nameStatus.kind !== 'new'" class="help">
      应用前不会修改配置；{{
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

.group-header,
.group-tags,
.notice-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.group-header,
.notice-row {
  justify-content: space-between;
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

.name-notice {
  display: grid;
  gap: 0.35rem;
  padding: 0.55rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface-muted);
}

.name-notice--warning {
  border-color: var(--warning-border);
  background: var(--warning-soft);
  color: var(--warning);
}

.name-notice--danger {
  border-color: var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
}

.name-notice--confirmed {
  border-color: var(--success-border);
  background: var(--success-soft);
  color: var(--success);
}

.notice-text {
  font-size: 0.79rem;
  line-height: 1.45;
  overflow-wrap: anywhere;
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
