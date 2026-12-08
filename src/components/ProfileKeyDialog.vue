<script setup lang="ts">
import { ElButton, ElDialog } from 'element-plus'
import { onBeforeUnmount, shallowRef, useId, useTemplateRef, watch } from 'vue'
import type { ProfileAuthMode, ProfileKeyEdit } from '../types/cliProfile'
import ProfileAuthModeSelect from './ProfileAuthModeSelect.vue'

const props = defineProps<{
  edit: Readonly<ProfileKeyEdit> | null
  saving: boolean
  save: (newKey: string) => Promise<void>
  applyProviderKey: (apiKeyId: string) => Promise<void>
  keepCurrentKey: () => Promise<void>
}>()

const emit = defineEmits<{ cancel: []; 'change-mode': [mode: ProfileAuthMode] }>()
const keyInput = useTemplateRef<HTMLInputElement>('keyInput')
const providerKeyOptions = useTemplateRef<HTMLFieldSetElement>('providerKeyOptions')
const inputId = useId()
const noteId = useId()
const providerKeysHelpId = useId()
const hasDraft = shallowRef(false)
const revealKey = shallowRef(false)

function clearDraft() {
  if (keyInput.value) keyInput.value.value = ''
  hasDraft.value = false
  revealKey.value = false
}

watch(() => props.edit?.token, clearDraft)
onBeforeUnmount(clearDraft)

function submit() {
  if (!props.edit || props.saving) return
  const key = keyInput.value?.value.trim() ?? ''
  if (!key) return
  clearDraft()
  void props.save(key)
}

function applySavedKey(apiKeyId: string) {
  if (!props.edit || props.saving) return
  clearDraft()
  void props.applyProviderKey(apiKeyId)
}

function cancel() {
  if (!props.edit || props.saving) return
  clearDraft()
  emit('cancel')
}

function focusEditor() {
  ;(providerKeyOptions.value ?? keyInput.value)?.focus()
}

function changeMode(mode: ProfileAuthMode) {
  clearDraft()
  emit('change-mode', mode)
}

function keepKey() {
  if (!props.edit?.canKeepCurrentKey || props.saving) return
  clearDraft()
  void props.keepCurrentKey()
}
</script>

<template>
  <ElDialog
    :model-value="Boolean(edit)"
    :title="`${edit?.replacesValue ? '更换' : '设置'} Profile Key`"
    width="min(32rem, calc(100vw - 2rem))"
    top="min(8vh, 3rem)"
    :close-on-click-modal="false"
    :close-on-press-escape="!saving"
    :show-close="false"
    destroy-on-close
    :aria-describedby="noteId"
    @opened="focusEditor"
    @close="cancel"
  >
    <form v-if="edit" class="key-form" aria-label="设置 Profile Key" :aria-busy="saving" @submit.prevent="submit">
      <label class="key-field">
        <span class="key-label">认证方式</span>
        <ProfileAuthModeSelect :model-value="edit.authMode" :disabled="saving" @update:model-value="changeMode" />
      </label>

      <dl class="key-target">
        <div>
          <dt>Profile / 供应商</dt>
          <dd>{{ edit.profileName }} / {{ edit.providerId }}<template v-if="edit.host"> · {{ edit.host }}</template></dd>
        </div>
        <div>
          <dt>{{ edit.authMode === 'envKey' ? '目标变量' : '目标配置' }}</dt>
          <dd><code class="mono">{{ edit.authMode === 'envKey' ? edit.variable : `${edit.profileName}.config.toml` }}</code></dd>
        </div>
      </dl>

      <div class="impact-box">
        <p v-if="edit.authMode === 'envKey'" :id="noteId" class="key-note">
          {{ edit.isolatesVariable || edit.authMode !== edit.currentAuthMode ? '将设置专用用户变量，并更新当前 Profile 的认证引用。' : '仅写入 Windows 当前用户变量，不改 Codex 配置。' }}用户环境变量不是加密密钥库。
        </p>
        <p v-else :id="noteId" class="key-note">
          Token 将以明文写入当前 Profile TOML，事务备份也可能包含 Token。在原终端重新启动 Codex 后生效。
        </p>
        <p v-if="edit.createsLocalProvider" class="key-note">
          为避免默认认证覆盖本次选择，将为当前 Profile 建立独立的供应商配置快照；其他 Profile 不变。
        </p>
        <p v-if="edit.isolatesVariable" class="key-note">
          将为当前 Profile 设置专用变量并更新其引用，原变量保持不变。
        </p>
        <p v-if="!edit.replacesValue && edit.relayProcessHasValue" class="key-note">
          将创建用户变量，不会导入当前 Relay 进程中的值。
        </p>
      </div>

      <ElButton
        v-if="edit.canKeepCurrentKey && edit.authMode !== edit.currentAuthMode"
        native-type="button"
        type="primary"
        plain
        :disabled="saving"
        @click="keepKey"
      >
        沿用当前 Key 并保存方式
      </ElButton>

      <fieldset
        v-if="edit.providerKeys.length"
        ref="providerKeyOptions"
        class="provider-key-options"
        tabindex="-1"
        :aria-describedby="providerKeysHelpId"
      >
        <legend>直接复用同供应商已保存的 Key</legend>
        <p :id="providerKeysHelpId" class="key-note">点击名称即立即保存到当前 Profile 所选的认证目标。</p>
        <div class="provider-key-list">
          <ElButton
            v-for="entry in edit.providerKeys"
            :key="entry.id"
            class="provider-key-button"
            size="small"
            native-type="button"
            :aria-label="`使用已保存的 Key：${entry.name}`"
            :disabled="saving"
            @click="applySavedKey(entry.id)"
          >
            {{ entry.name }}
          </ElButton>
        </div>
      </fieldset>
      <p v-else class="key-note">没有可复用的同供应商 Key，请在下方手动输入。</p>

      <div class="key-field">
        <label :for="inputId" class="key-label">手动输入新 Key</label>
        <div class="manual-input-row">
          <input
            :id="inputId"
            ref="keyInput"
            class="profile-key-field"
            :type="revealKey ? 'text' : 'password'"
            name="profile-new-key"
            placeholder="粘贴新的 API Key"
            autocomplete="off"
            :spellcheck="false"
            maxlength="4096"
            :disabled="saving"
            @input="hasDraft = Boolean(keyInput?.value.trim())"
          />
          <ElButton
            native-type="button"
            size="small"
            :aria-label="revealKey ? '隐藏输入的新 Key' : '显示输入的新 Key'"
            @click="revealKey = !revealKey"
          >
            {{ revealKey ? '隐藏' : '显示' }}
          </ElButton>
        </div>
      </div>

      <div class="key-form-actions">
        <ElButton native-type="button" aria-label="取消编辑 Key" :disabled="saving" @click="cancel">取消</ElButton>
        <ElButton type="primary" native-type="submit" :loading="saving" :disabled="!hasDraft">
          {{ edit.authMode === 'envKey' ? '保存到 Windows 用户变量' : '保存到 Profile 配置' }}
        </ElButton>
      </div>
    </form>
  </ElDialog>
</template>

<style scoped>
.key-form {
  display: grid;
  gap: 0.65rem;
  overflow-wrap: anywhere;
}

.key-field {
  display: grid;
  gap: 0.3rem;
}

.key-target {
  display: grid;
  gap: 0.35rem;
  margin: 0;
  padding: 0.55rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface-muted);
  font-size: 0.82rem;
}

.key-target div {
  display: grid;
  grid-template-columns: 7rem minmax(0, 1fr);
  gap: 0.5rem;
}

.key-target dt {
  color: var(--text-tertiary);
}

.key-target dd,
.key-note {
  margin: 0;
}

.impact-box {
  display: grid;
  gap: 0.3rem;
  padding: 0.5rem 0.7rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
}

.key-note {
  font-size: 0.8rem;
  color: var(--text-secondary);
  line-height: 1.5;
}

.key-label {
  color: var(--text-primary);
  font-size: 0.84rem;
  font-weight: 600;
}

.provider-key-options {
  display: grid;
  gap: 0.4rem;
  min-inline-size: 0;
  margin: 0;
  padding: 0.55rem 0.7rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
}

.provider-key-options legend {
  padding-inline: 0.25rem;
  color: var(--text-primary);
  font-size: 0.83rem;
  font-weight: 600;
}

.provider-key-list {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
  max-block-size: min(8rem, 25vh);
  padding: 0.1rem;
  overflow: auto;
}

.provider-key-button {
  max-inline-size: 100%;
  white-space: normal;
  text-align: start;
}

.manual-input-row {
  display: flex;
  align-items: center;
  gap: 0.45rem;
}

.profile-key-field {
  box-sizing: border-box;
  flex: 1;
  min-width: 0;
  min-height: 36px;
  padding: 0.35rem 0.7rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  color: var(--text-primary);
  background: var(--surface);
  font: inherit;
}

.profile-key-field:focus-visible,
.provider-key-options:focus-visible {
  outline: 2.5px solid color-mix(in srgb, var(--accent) 48%, transparent);
  outline-offset: 1px;
}

.key-form-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.55rem;
  margin-top: 0.25rem;
}
</style>
