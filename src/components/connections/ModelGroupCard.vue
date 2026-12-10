<script setup lang="ts">
import { ElButton, ElCard, ElCheckbox, ElInput, ElOption, ElSelect, ElTag } from 'element-plus'
import type { ModelGroupChoice, ProfileNameStatus } from '../../types/modelGroups'
import { formatProfileCommand } from '../../utils/cliProfileNaming'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'

const props = withDefaults(
  defineProps<{
    groupId: string
    models: readonly string[]
    keys: readonly { id: string; name: string }[]
    drafts: readonly ModelGroupChoice[]
    nameStatuses?: readonly ProfileNameStatus[]
    busy: boolean
  }>(),
  {
    nameStatuses: () => [],
  },
)

const emit = defineEmits<{
  change: [groupId: string, drafts: ModelGroupChoice[]]
  expandKeys: [groupId: string]
  collapseSingle: [groupId: string]
}>()

function statusAt(index: number): ProfileNameStatus {
  return props.nameStatuses[index] ?? { kind: 'new' }
}

function badgeFor(draft: ModelGroupChoice, status: ProfileNameStatus) {
  switch (status.kind) {
    case 'managed':
      return draft.reuseExisting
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
}

function isKeyTakenBySibling(index: number, keyId: string): boolean {
  return props.drafts.some((item, idx) => idx !== index && item.keyId === keyId)
}

function updateRow(index: number, next: ModelGroupChoice) {
  const updated = props.drafts.map((item, idx) => (idx === index ? next : item))
  emit('change', props.groupId, updated)
}

function removeRow(index: number) {
  if (props.drafts.length <= 1) return
  const updated = props.drafts.filter((_, idx) => idx !== index)
  emit('change', props.groupId, updated)
}
</script>

<template>
  <ElCard class="model-group-card" shadow="never">
    <header class="group-header">
      <div class="group-title-wrap">
        <h3>{{ models.length }} 个模型 · {{ keys.length }} 把 Key</h3>
        <div class="group-tags">
          <ElTag
            v-if="drafts.length === 1 && drafts[0] && badgeFor(drafts[0], statusAt(0))"
            size="small"
            effect="plain"
            :type="badgeFor(drafts[0], statusAt(0))!.type"
          >
            {{ badgeFor(drafts[0], statusAt(0))!.label }}
          </ElTag>
          <ElTag v-if="drafts.length > 1" size="small" effect="plain" type="success">
            并行生成 {{ drafts.length }} 个独立 Profile
          </ElTag>
          <ElTag size="small" effect="plain" type="info">共享此模型集合</ElTag>
        </div>
      </div>

      <div v-if="keys.length > 1" class="group-mode-actions">
        <ElButton
          v-if="drafts.length < keys.length"
          size="small"
          type="primary"
          plain
          native-type="button"
          :disabled="busy"
          @click="emit('expandKeys', groupId)"
        >
          按 Key 拆分并行（{{ keys.length }} 把）
        </ElButton>
        <ElButton
          v-if="drafts.length > 1"
          size="small"
          native-type="button"
          :disabled="busy"
          @click="emit('collapseSingle', groupId)"
        >
          收起为单 Profile
        </ElButton>
      </div>
    </header>

    <details class="models-disclosure">
      <summary>展开查看该组全部 {{ models.length }} 个模型</summary>
      <ul class="models-list">
        <li v-for="model in models" :key="model"><code class="mono">{{ model }}</code></li>
      </ul>
    </details>

    <div class="draft-rows">
      <div
        v-for="(draft, index) in drafts"
        :key="`${groupId}-${index}`"
        class="draft-row"
        :class="{ 'draft-row--multi': drafts.length > 1 }"
      >
        <div v-if="drafts.length > 1" class="draft-row-head">
          <div class="draft-row-title">
            <span class="row-index">并行项 {{ index + 1 }}</span>
            <code class="mono cmd-chip">{{ formatProfileCommand(draft.profileName) }}</code>
            <ElTag
              v-if="badgeFor(draft, statusAt(index))"
              size="small"
              effect="plain"
              :type="badgeFor(draft, statusAt(index))!.type"
            >
              {{ badgeFor(draft, statusAt(index))!.label }}
            </ElTag>
          </div>
          <ElButton
            size="small"
            type="danger"
            plain
            native-type="button"
            :disabled="busy"
            :aria-label="`移除分组 ${groupId} 第 ${index + 1} 项`"
            @click="removeRow(index)"
          >
            移除
          </ElButton>
        </div>

        <div class="group-fields">
          <label class="group-field">
            <span>Profile 名称</span>
            <ElInput
              :model-value="draft.profileName"
              :disabled="busy"
              :aria-label="
                drafts.length === 1
                  ? `分组 ${draft.groupId} 的 Profile 名称`
                  : `分组 ${draft.groupId} 第 ${index + 1} 项的 Profile 名称`
              "
              @update:model-value="
                updateRow(index, { ...draft, profileName: String($event), reuseExisting: false })
              "
            />
          </label>
          <label class="group-field">
            <span>使用 Key</span>
            <ElSelect
              :model-value="draft.keyId"
              :disabled="busy"
              :aria-label="
                drafts.length === 1
                  ? '选择组内 Key'
                  : `选择分组 ${draft.groupId} 第 ${index + 1} 项的 Key`
              "
              placeholder="请手动选择一把 Key"
              @update:model-value="updateRow(index, { ...draft, keyId: String($event) })"
            >
              <ElOption
                v-for="key in keys"
                :key="key.id"
                :value="key.id"
                :label="key.name"
                :disabled="isKeyTakenBySibling(index, key.id)"
              />
            </ElSelect>
          </label>
          <label class="group-field">
            <span>初始模型</span>
            <ElSelect
              :model-value="draft.model"
              filterable
              :disabled="busy"
              :aria-label="
                drafts.length === 1
                  ? '选择分组模型'
                  : `选择分组 ${draft.groupId} 第 ${index + 1} 项的模型`
              "
              placeholder="从获取的列表选择"
              @update:model-value="updateRow(index, { ...draft, model: String($event) })"
            >
              <ElOption v-for="model in models" :key="model" :value="model" :label="model" />
            </ElSelect>
          </label>
          <label class="group-field">
            <span>认证方式</span>
            <ProfileAuthModeSelect
              :model-value="draft.authMode ?? 'bearerToken'"
              :label="
                drafts.length === 1
                  ? '选择分组认证方式'
                  : `选择分组 ${draft.groupId} 第 ${index + 1} 项的认证方式`
              "
              :disabled="busy"
              @update:model-value="updateRow(index, { ...draft, authMode: $event })"
            />
          </label>
        </div>

        <div
          v-if="statusAt(index).kind === 'managed'"
          class="name-notice"
          :class="draft.reuseExisting ? 'name-notice--confirmed' : 'name-notice--warning'"
        >
          <ElCheckbox
            :model-value="draft.reuseExisting"
            :disabled="busy"
            @update:model-value="updateRow(index, { ...draft, reuseExisting: Boolean($event) })"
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

        <div v-else-if="statusAt(index).kind === 'unmanaged'" class="name-notice name-notice--danger" role="alert">
          <p class="notice-text">
            配置目录中已存在 <code class="mono">{{ draft.profileName }}.config.toml</code>，但不属于模型分组受管配置，无法直接覆盖。请更换 Profile 名称（外部或手动创建的同名文件不会被覆盖）。
          </p>
        </div>

        <div v-else-if="statusAt(index).kind === 'caseMismatch'" class="name-notice name-notice--warning" role="alert">
          <div class="notice-row">
            <p class="notice-text">
              已有受管分组「<code class="mono">{{ (statusAt(index) as { kind: 'caseMismatch'; matchedName: string }).matchedName }}</code>」（区分大小写），请改用原名称并确认更新，或改用其他新名称。
            </p>
            <ElButton
              size="small"
              native-type="button"
              :disabled="busy"
              @click="
                updateRow(index, {
                  ...draft,
                  profileName: (statusAt(index) as { kind: 'caseMismatch'; matchedName: string }).matchedName,
                  reuseExisting: false,
                })
              "
            >
              改用原名称「{{ (statusAt(index) as { kind: 'caseMismatch'; matchedName: string }).matchedName }}」
            </ElButton>
          </div>
        </div>

        <div v-else-if="statusAt(index).kind === 'duplicate'" class="name-notice name-notice--danger" role="alert">
          <p class="notice-text">
            与本批次其他分组的 Profile 名称重复，请修改为不同名称。
          </p>
        </div>

        <div v-else-if="statusAt(index).kind === 'invalid'" class="name-notice name-notice--danger" role="alert">
          <p class="notice-text">
            Profile 名称仅支持英文字母、数字、<code>-</code> 和 <code>_</code>（不超过 240 个字符，不能含空格）。
          </p>
        </div>

        <p v-else-if="statusAt(index).kind === 'new'" class="help">
          将新建独立文件 <code class="mono">{{ draft.profileName }}.config.toml</code>；应用前不会修改配置。{{
            draft.authMode === 'envKey'
              ? '环境变量模式应用后需刷新终端环境。'
              : 'Token 模式写入 Profile TOML 及事务备份，原终端重启 Codex 即可。'
          }}
        </p>

        <p v-if="statusAt(index).kind !== 'new'" class="help">
          应用前不会修改配置；{{
            draft.authMode === 'envKey'
              ? '环境变量模式应用后需刷新终端环境。'
              : 'Token 模式写入 Profile TOML 及事务备份，原终端重启 Codex 即可。'
          }}
        </p>
      </div>
    </div>
  </ElCard>
</template>

<style scoped>
.model-group-card :deep(.el-card__body) {
  display: grid;
  gap: 0.6rem;
  padding: 0.85rem 0.95rem;
}

.group-header,
.group-title-wrap,
.group-tags,
.group-mode-actions,
.draft-row-head,
.draft-row-title,
.notice-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.group-header,
.draft-row-head,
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
  background: var(--surface-muted);
  padding: 0.4rem 0.65rem;
  font-size: 0.8rem;
}

.models-disclosure summary {
  cursor: pointer;
  color: var(--text-secondary);
}

.models-list {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
  margin: 0.5rem 0 0.1rem;
  padding: 0;
  list-style: none;
}

.models-list li code {
  display: inline-block;
  padding: 0.12rem 0.42rem;
  border-radius: 4px;
  border: 1px solid var(--border);
  background: var(--surface);
  font-size: 0.76rem;
}

.draft-rows {
  display: grid;
  gap: 0.65rem;
}

.draft-row {
  display: grid;
  gap: 0.55rem;
}

.draft-row--multi {
  padding: 0.65rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
}

.row-index {
  font-size: 0.8rem;
  font-weight: 600;
  color: var(--text-primary);
}

.cmd-chip {
  padding: 0.12rem 0.4rem;
  border-radius: 4px;
  border: 1px solid var(--border);
  background: var(--surface);
  font-size: 0.76rem;
  color: var(--text-secondary);
}

.group-fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(11.5rem, 1fr));
  gap: 0.55rem;
}

.group-field {
  display: grid;
  gap: 0.25rem;
  font-size: 0.8rem;
  color: var(--text-secondary);
  min-width: 0;
}

.name-notice {
  display: grid;
  gap: 0.3rem;
  padding: 0.55rem 0.7rem;
  border-radius: var(--radius-md);
  font-size: 0.8rem;
}

.name-notice--warning {
  border: 1px solid var(--warning-border);
  background: var(--warning-soft);
}

.name-notice--confirmed {
  border: 1px solid var(--success-border);
  background: var(--success-soft);
}

.name-notice--danger {
  border: 1px solid var(--danger-border);
  background: var(--danger-soft);
}

.notice-text {
  color: var(--text-secondary);
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.help {
  font-size: 0.78rem;
  color: var(--text-tertiary);
  overflow-wrap: anywhere;
}
</style>
