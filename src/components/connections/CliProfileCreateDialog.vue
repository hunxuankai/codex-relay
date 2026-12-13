<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElCheckbox, ElDialog, ElInput, ElOption, ElSelect, ElTag } from 'element-plus'
import type { ProfileAuthMode } from '../../types/cliProfile'
import type { ConnectionBinding, ConnectionProfile, CreateCliProfileEntry } from '../../types/connection'
import {
  formatProfileCommand,
  MODEL_ID_PATTERN,
  PROFILE_NAME_PATTERN,
  suggestCliProfileName,
} from '../../utils/cliProfileNaming'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'

interface KeyProfileRow {
  apiKeyId: string
  keyName: string
  selected: boolean
  profileName: string
  overwriteExisting: boolean
}

type RowNameStatus =
  | { kind: 'empty' }
  | { kind: 'invalid' }
  | { kind: 'duplicate' }
  | { kind: 'caseMismatch'; matchedName: string }
  | { kind: 'existingManaged' }
  | { kind: 'existingUnmanaged' }
  | { kind: 'new' }

const props = withDefaults(
  defineProps<{
    open: boolean
    profiles: readonly ConnectionProfile[]
    cliBindings: Readonly<Record<string, ConnectionBinding>>
    existingProfileNames: readonly string[]
    initialConnectionId?: string | null
    busy: boolean
    errorMessage?: string | null
  }>(),
  {
    initialConnectionId: null,
    errorMessage: null,
  },
)

const emit = defineEmits<{
  submit: [
    payload: {
      connectionId: string
      baseUrlId: string
      entries: CreateCliProfileEntry[]
    },
  ]
  cancel: []
}>()

const connectionId = shallowRef('')
const baseUrlId = shallowRef('')
const authMode = shallowRef<ProfileAuthMode>('bearerToken')
const defaultModel = shallowRef('')
const rows = shallowRef<KeyProfileRow[]>([])
const attempted = shallowRef(false)
const previousFocus = shallowRef<HTMLElement | null>(null)
let unmounted = false

const selectedConnection = computed(() =>
  props.profiles.find((item) => item.id === connectionId.value) ?? null,
)

function buildRowsForConnection(profile: ConnectionProfile | null) {
  if (!profile) {
    rows.value = []
    return
  }
  const used = new Set(props.existingProfileNames.map((name) => name.toLowerCase()))
  rows.value = profile.apiKeys.map((key, index) => ({
    apiKeyId: key.id,
    keyName: key.name,
    selected: true,
    profileName: suggestCliProfileName(profile.name, profile.id, key.name, index, used),
    overwriteExisting: false,
  }))
}

function initializeDialog() {
  attempted.value = false
  authMode.value = 'bearerToken'
  defaultModel.value = ''
  const target =
    (props.initialConnectionId
      ? props.profiles.find((item) => item.id === props.initialConnectionId)
      : null) ??
    (props.profiles.length === 1 ? props.profiles[0] : null)
  connectionId.value = target?.id ?? ''
  baseUrlId.value = target && target.baseUrls.length === 1 ? (target.baseUrls[0]?.id ?? '') : ''
  buildRowsForConnection(target ?? null)
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      initializeDialog()
      return
    }
    attempted.value = false
    rows.value = []
    await nextTick()
    if (!unmounted && previousFocus.value?.isConnected) {
      previousFocus.value.focus()
    }
    previousFocus.value = null
  },
  { immediate: true },
)

watch(
  () => props.profiles,
  () => {
    if (props.open && !connectionId.value && props.profiles.length > 0) {
      initializeDialog()
    }
  },
)

onBeforeUnmount(() => {
  unmounted = true
  previousFocus.value = null
})

function handleConnectionChange(nextId: string) {
  connectionId.value = nextId
  const target = props.profiles.find((item) => item.id === nextId) ?? null
  baseUrlId.value = target && target.baseUrls.length === 1 ? (target.baseUrls[0]?.id ?? '') : ''
  buildRowsForConnection(target)
}

function updateRow(apiKeyId: string, patch: Partial<KeyProfileRow>) {
  rows.value = rows.value.map((row) =>
    row.apiKeyId === apiKeyId ? { ...row, ...patch } : row,
  )
}

const selectedRows = computed(() => rows.value.filter((row) => row.selected))
const allSelected = computed(
  () => rows.value.length > 0 && selectedRows.value.length === rows.value.length,
)
const someSelected = computed(
  () => selectedRows.value.length > 0 && selectedRows.value.length < rows.value.length,
)

function toggleSelectAll(checked: boolean) {
  rows.value = rows.value.map((row) => ({ ...row, selected: checked }))
}

const modelError = computed(() => {
  const trimmed = defaultModel.value.trim()
  if (!trimmed) return ''
  return MODEL_ID_PATTERN.test(trimmed)
    ? ''
    : '默认模型仅支持字母、数字与 - _ . / :，不能以 - 开头，且不超过 240 字节。'
})

const rowStatuses = computed<Record<string, RowNameStatus>>(() => {
  const managedExact = new Set(Object.keys(props.cliBindings))
  const existingExact = new Set(props.existingProfileNames)
  const existingLower = new Map<string, string>()
  for (const name of props.existingProfileNames) {
    existingLower.set(name.toLowerCase(), name)
  }
  for (const name of Object.keys(props.cliBindings)) {
    if (!existingLower.has(name.toLowerCase())) {
      existingLower.set(name.toLowerCase(), name)
    }
  }
  const batchCounts = new Map<string, number>()
  for (const row of selectedRows.value) {
    const key = row.profileName.trim().toLowerCase()
    if (key) batchCounts.set(key, (batchCounts.get(key) ?? 0) + 1)
  }
  const result: Record<string, RowNameStatus> = {}
  for (const row of rows.value) {
    if (!row.selected) {
      result[row.apiKeyId] = { kind: 'new' }
      continue
    }
    const name = row.profileName.trim()
    if (!name) {
      result[row.apiKeyId] = { kind: 'empty' }
      continue
    }
    if (!PROFILE_NAME_PATTERN.test(name)) {
      result[row.apiKeyId] = { kind: 'invalid' }
      continue
    }
    const lower = name.toLowerCase()
    if ((batchCounts.get(lower) ?? 0) > 1) {
      result[row.apiKeyId] = { kind: 'duplicate' }
      continue
    }
    if (existingExact.has(name)) {
      result[row.apiKeyId] = managedExact.has(name)
        ? { kind: 'existingManaged' }
        : { kind: 'existingUnmanaged' }
      continue
    }
    const matchedName = existingLower.get(lower)
    if (matchedName && existingExact.has(matchedName)) {
      result[row.apiKeyId] = { kind: 'caseMismatch', matchedName }
      continue
    }
    if (matchedName && managedExact.has(matchedName) && matchedName !== name) {
      result[row.apiKeyId] = { kind: 'caseMismatch', matchedName }
      continue
    }
    result[row.apiKeyId] = { kind: 'new' }
  }
  return result
})

const submitDisabledReason = computed(() => {
  if (props.busy) return '正在创建 CLI Profiles…'
  if (!connectionId.value) return '请先选择连接档案'
  if (!baseUrlId.value) return '请选择 Base URL'
  if (!selectedRows.value.length) return '请至少勾选一把 Key'
  if (modelError.value) return modelError.value
  for (const row of selectedRows.value) {
    const status = rowStatuses.value[row.apiKeyId]
    const name = row.profileName.trim()
    if (!status) continue
    if (status.kind === 'empty') return `请为「${row.keyName}」填写 Profile 名称`
    if (status.kind === 'invalid') {
      return `Profile「${name}」名称格式不合法，仅支持字母、数字、- 和 _`
    }
    if (status.kind === 'duplicate') {
      return `Profile「${name}」与本批次其他已选 Key 重名，请修改`
    }
    if (status.kind === 'caseMismatch') {
      return `Profile「${name}」与已有 Profile「${status.matchedName}」仅大小写不同，请改用原名称或新名称`
    }
    if (
      (status.kind === 'existingManaged' || status.kind === 'existingUnmanaged') &&
      !row.overwriteExisting
    ) {
      return `Profile「${name}」已存在，请改名或勾选该行的“确认覆盖已有 Profile”`
    }
  }
  return undefined
})

const canSubmit = computed(() => !submitDisabledReason.value)

function badgeFor(row: KeyProfileRow) {
  const status = rowStatuses.value[row.apiKeyId]
  if (!row.selected || !status) return null
  switch (status.kind) {
    case 'existingManaged':
      return row.overwriteExisting
        ? { type: 'success' as const, label: '将覆盖已有受管 Profile' }
        : { type: 'warning' as const, label: '已有受管 Profile · 待确认覆盖' }
    case 'existingUnmanaged':
      return row.overwriteExisting
        ? { type: 'success' as const, label: '将备份并覆盖已有文件' }
        : { type: 'warning' as const, label: '目录已有同名文件 · 待确认覆盖' }
    case 'caseMismatch':
      return { type: 'warning' as const, label: '与已有名称仅大小写不同' }
    case 'duplicate':
      return { type: 'danger' as const, label: '本批次重名' }
    case 'invalid':
      return { type: 'danger' as const, label: '名称格式不合法' }
    case 'empty':
      return { type: 'danger' as const, label: '请填写名称' }
    case 'new':
      return { type: 'info' as const, label: '新建 Profile' }
  }
}

function submit() {
  if (props.busy) return
  attempted.value = true
  if (!canSubmit.value) return
  const trimmedModel = defaultModel.value.trim()
  emit('submit', {
    connectionId: connectionId.value,
    baseUrlId: baseUrlId.value,
    entries: selectedRows.value.map((row) => {
      const status = rowStatuses.value[row.apiKeyId]
      const isExisting = status?.kind === 'existingManaged' || status?.kind === 'existingUnmanaged'
      return {
        profileName: row.profileName.trim(),
        apiKeyId: row.apiKeyId,
        authMode: authMode.value,
        ...(trimmedModel ? { model: trimmedModel } : {}),
        overwriteExisting: isExisting ? row.overwriteExisting : false,
      }
    }),
  })
}

function handleDialogToggle(value: boolean) {
  if (!value && props.open && !props.busy) emit('cancel')
}
</script>

<template>
  <ElDialog
    class="cli-profile-create-dialog"
    :model-value="open"
    title="从连接档案批量新建 CLI Profiles"
    width="min(46rem, calc(100vw - 2rem))"
    top="min(5vh, 2rem)"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @update:model-value="handleDialogToggle"
  >
    <template v-if="open">
    <p class="dialog-intro">
      为同一供应商的多把 Key 分别生成独立的 <code>*.config.toml</code>，可在不同终端同时运行各自的
      <code>codex -p &lt;name&gt;</code>，互不串号且不影响全局配置。
    </p>

    <div v-if="errorMessage" class="dialog-error" role="alert">
      {{ errorMessage }}
    </div>

    <div v-if="!profiles.length" class="empty-connections">
      还没有可用的连接档案。请先在「连接档案」页面新建档案并添加地址与 API Key。
    </div>

    <form v-else class="create-form" @submit.prevent="submit">
      <div class="top-fields">
        <label class="form-field">
          <span>连接档案</span>
          <ElSelect
            :model-value="connectionId"
            :disabled="busy"
            aria-label="选择要创建 Profile 的连接档案"
            placeholder="请选择连接档案"
            @update:model-value="handleConnectionChange(String($event))"
          >
            <ElOption
              v-for="item in profiles"
              :key="item.id"
              :value="item.id"
              :label="`${item.name}（${item.apiKeys.length} 把 Key）`"
            />
          </ElSelect>
        </label>

        <label class="form-field">
          <span>Base URL</span>
          <ElSelect
            v-model="baseUrlId"
            :disabled="busy || !selectedConnection"
            aria-label="选择新建 Profile 的 Base URL"
            placeholder="请选择服务地址"
          >
            <ElOption
              v-for="url in selectedConnection?.baseUrls ?? []"
              :key="url.id"
              :value="url.id"
              :label="`${url.name} · ${url.url}`"
            />
          </ElSelect>
        </label>

        <label class="form-field">
          <span>认证方式</span>
          <ProfileAuthModeSelect
            v-model="authMode"
            label="选择新建 Profile 认证方式"
            :disabled="busy"
          />
        </label>

        <label class="form-field">
          <span>默认模型（可选）</span>
          <ElInput
            v-model="defaultModel"
            :disabled="busy"
            aria-label="可选默认模型"
            placeholder="留空则不固定模型，启动时可自由指定 -m"
          />
          <span v-if="modelError" class="field-error">{{ modelError }}</span>
        </label>
      </div>

      <p class="mode-hint">
        <template v-if="authMode === 'bearerToken'">
          推荐多终端并行使用「配置内 Token」：写入独立 <code>*.config.toml</code>，原终端重启 Codex 即生效，不改动 Windows 环境变量。
        </template>
        <template v-else>
          「Windows 用户环境变量」会为每个 Profile 分配独立的专用用户变量，创建后需在新终端或刷新环境后生效。
        </template>
      </p>

      <section v-if="selectedConnection" class="keys-section" aria-label="选择要生成的 Key">
        <header class="keys-header">
          <ElCheckbox
            :model-value="allSelected"
            :indeterminate="someSelected"
            :disabled="busy || !rows.length"
            @update:model-value="toggleSelectAll(Boolean($event))"
          >
            全选 Key（已选 {{ selectedRows.length }} / {{ rows.length }} 把）
          </ElCheckbox>
          <span class="keys-summary">每勾选一把 Key 生成一个独立 Profile 文件</span>
        </header>

        <p v-if="!rows.length" class="empty-keys">该连接档案暂无可用 Key，请先在连接档案中添加 Key。</p>

        <ul v-else class="key-rows">
          <li
            v-for="row in rows"
            :key="row.apiKeyId"
            class="key-row"
            :class="{ 'key-row--unchecked': !row.selected }"
          >
            <div class="key-row-main">
              <ElCheckbox
                :model-value="row.selected"
                :disabled="busy"
                :aria-label="`选择密钥 ${row.keyName}`"
                @update:model-value="updateRow(row.apiKeyId, { selected: Boolean($event) })"
              >
                <strong class="key-label">{{ row.keyName }}</strong>
              </ElCheckbox>

              <ElInput
                :model-value="row.profileName"
                size="small"
                :disabled="busy || !row.selected"
                :aria-label="`密钥 ${row.keyName} 的 Profile 名称`"
                placeholder="例如 vendor-k1"
                @update:model-value="
                  updateRow(row.apiKeyId, {
                    profileName: String($event),
                    overwriteExisting: false,
                  })
                "
              />

              <code class="command-preview mono">{{ formatProfileCommand(row.profileName) }}</code>

              <ElTag
                v-if="badgeFor(row)"
                size="small"
                effect="plain"
                :type="badgeFor(row)!.type"
              >
                {{ badgeFor(row)!.label }}
              </ElTag>
            </div>

            <div
              v-if="
                row.selected &&
                (rowStatuses[row.apiKeyId]?.kind === 'existingManaged' ||
                  rowStatuses[row.apiKeyId]?.kind === 'existingUnmanaged')
              "
              class="row-notice"
              :class="row.overwriteExisting ? 'row-notice--confirmed' : 'row-notice--warning'"
            >
              <ElCheckbox
                :model-value="row.overwriteExisting"
                :disabled="busy"
                @update:model-value="updateRow(row.apiKeyId, { overwriteExisting: Boolean($event) })"
              >
                确认覆盖已有 Profile「{{ row.profileName.trim() }}」
              </ElCheckbox>
              <span class="notice-copy">
                {{
                  rowStatuses[row.apiKeyId]?.kind === 'existingManaged'
                    ? '将自动备份原配置，并按所选档案地址、Key 与认证方式更新该受管 Profile。'
                    : '目录中已存在同名未受管文件；勾选后将先自动备份原文件，再用 toml_edit 接管并保留未知字段。'
                }}
              </span>
            </div>

            <div
              v-else-if="row.selected && rowStatuses[row.apiKeyId]?.kind === 'caseMismatch'"
              class="row-notice row-notice--warning"
            >
              <span class="notice-copy">
                目录中已存在仅大小写不同的 Profile「{{
                  (rowStatuses[row.apiKeyId] as { kind: 'caseMismatch'; matchedName: string }).matchedName
                }}」。
              </span>
              <ElButton
                size="small"
                native-type="button"
                :disabled="busy"
                @click="
                  updateRow(row.apiKeyId, {
                    profileName: (rowStatuses[row.apiKeyId] as { kind: 'caseMismatch'; matchedName: string })
                      .matchedName,
                    overwriteExisting: false,
                  })
                "
              >
                改用原名称「{{
                  (rowStatuses[row.apiKeyId] as { kind: 'caseMismatch'; matchedName: string }).matchedName
                }}」
              </ElButton>
            </div>
          </li>
        </ul>
      </section>

      <p v-if="submitDisabledReason && (attempted || selectedRows.length > 0)" class="submit-hint" role="note">
        {{ submitDisabledReason }}
      </p>

      <footer class="dialog-footer">
        <ElButton native-type="button" :disabled="busy" @click="emit('cancel')">取消</ElButton>
        <ElButton
          native-type="submit"
          type="primary"
          :loading="busy"
          :disabled="!canSubmit"
        >
          {{
            selectedRows.length > 1
              ? `创建 ${selectedRows.length} 个 Profile`
              : '创建 Profile'
          }}
        </ElButton>
      </footer>
    </form>
    </template>
  </ElDialog>
</template>

<style scoped>
:global(.cli-profile-create-dialog) {
  display: flex;
  flex-direction: column;
  max-height: calc(100dvh - 4rem);
}

:global(.cli-profile-create-dialog .el-dialog__body) {
  min-height: 0;
  overflow-y: auto;
}

.dialog-intro {
  margin: 0 0 0.75rem;
  font-size: 0.84rem;
  color: var(--text-secondary);
  line-height: 1.5;
}

.dialog-error {
  margin-bottom: 0.75rem;
  padding: 0.55rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 0.84rem;
}

.empty-connections,
.empty-keys {
  margin: 0;
  padding: 0.85rem;
  border-radius: var(--radius-md);
  border: 1px dashed var(--border);
  color: var(--text-secondary);
  font-size: 0.84rem;
}

.create-form {
  display: grid;
  gap: 0.75rem;
}

.top-fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr));
  gap: 0.65rem;
}

.form-field {
  display: grid;
  gap: 0.25rem;
  font-size: 0.82rem;
  color: var(--text-secondary);
  min-width: 0;
}

.field-error {
  color: var(--danger);
  font-size: 0.76rem;
}

.mode-hint {
  margin: 0;
  font-size: 0.8rem;
  color: var(--text-secondary);
  padding: 0.45rem 0.65rem;
  border-radius: var(--radius-md);
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
}

.keys-section {
  display: grid;
  gap: 0.5rem;
}

.keys-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.4rem;
}

.keys-summary {
  font-size: 0.78rem;
  color: var(--text-tertiary);
}

.key-rows {
  display: grid;
  gap: 0.5rem;
  margin: 0;
  padding: 0;
  list-style: none;
  max-height: 18rem;
  overflow-y: auto;
}

.key-row {
  display: grid;
  gap: 0.4rem;
  padding: 0.55rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface);
}

.key-row--unchecked {
  opacity: 0.62;
  background: var(--surface-muted);
}

.key-row-main {
  display: grid;
  grid-template-columns: minmax(7rem, 1fr) minmax(9rem, 1.2fr) auto auto;
  align-items: center;
  gap: 0.5rem;
}

.key-label {
  color: var(--text-primary);
  font-size: 0.84rem;
  overflow-wrap: anywhere;
}

.command-preview {
  padding: 0.18rem 0.45rem;
  border-radius: var(--radius-sm);
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
  font-size: 0.76rem;
  color: var(--text-secondary);
  white-space: nowrap;
}

.row-notice {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem 0.6rem;
  padding: 0.4rem 0.55rem;
  border-radius: var(--radius-sm);
  font-size: 0.78rem;
}

.row-notice--warning {
  background: var(--warning-soft);
  border: 1px solid var(--warning-border);
}

.row-notice--confirmed {
  background: var(--success-soft);
  border: 1px solid var(--success-border);
}

.notice-copy {
  color: var(--text-secondary);
  line-height: 1.4;
}

.submit-hint {
  margin: 0;
  font-size: 0.8rem;
  color: var(--text-secondary);
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
  padding-top: 0.35rem;
  border-top: 1px solid var(--border-subtle);
}

@media (max-width: 640px) {
  .key-row-main {
    grid-template-columns: 1fr;
    align-items: stretch;
  }
}
</style>
