<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, useTemplateRef, watch } from 'vue'
import { ElButton, ElDialog, ElOption, ElSelect, ElTag } from 'element-plus'
import type { ButtonInstance } from 'element-plus'
import * as relay from '../../services/tauri'
import type { ConnectionList, ConnectionReferenceRepair, ConnectionReferenceState } from '../../types/connection'
import type { ProfileAuthMode } from '../../types/cliProfile'
import { referenceReason, referenceStatusLabels } from '../../utils/connectionReferences'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'

const props = defineProps<{ reference: ConnectionReferenceState | null; catalog: ConnectionList | null }>()
const emit = defineEmits<{ close: []; saved: [catalog: ConnectionList] }>()
const repair = shallowRef<ConnectionReferenceRepair | null>(null)
const loading = shallowRef(false)
const busy = shallowRef(false)
const error = shallowRef<string | null>(null)
const connectionId = shallowRef('')
const urlId = shallowRef('')
const keyId = shallowRef('')
const authMode = shallowRef<ProfileAuthMode>('bearerToken')
const previousFocus = shallowRef<HTMLElement | null>(null)
const previousOwner = shallowRef<HTMLElement | null>(null)
const currentCatalog = shallowRef<ConnectionList | null>(null)
const dirty = shallowRef(false)
const safeAction = useTemplateRef<ButtonInstance>('safeAction')
let focusTimer: ReturnType<typeof setTimeout> | null = null
let sequence = 0
let active = true
let savedOperation = false

const selected = computed(() => currentCatalog.value?.profiles.find(item => item.id === connectionId.value))
const canSave = computed(() =>
  Boolean(
    repair.value?.canClear ||
    (repair.value?.canRebind &&
      selected.value?.baseUrls.some(item => item.id === urlId.value) &&
      selected.value.apiKeys.some(item => item.id === keyId.value)),
  ),
)
const registeredBinding = computed(() => {
  const target = props.reference
  return target && (target.scope === 'global' ? currentCatalog.value?.globalBindings[target.target] : currentCatalog.value?.cliBindings[target.target])
})

function modeLabel(mode?: ProfileAuthMode | null) {
  return mode === 'envKey' ? '环境变量' : mode === 'bearerToken' ? '配置内 Token' : '暂无法判定'
}

function scheduleSafeFocus() {
  if (focusTimer !== null) clearTimeout(focusTimer)
  focusTimer = setTimeout(() => {
    focusTimer = null
    if (active && props.reference && safeAction.value?.$el instanceof HTMLButtonElement) safeAction.value.$el.focus()
  }, 0)
}

function restoreFocus() {
  if (!active || props.reference) return
  const target = savedOperation && previousOwner.value?.isConnected
    ? previousOwner.value
    : previousFocus.value?.isConnected ? previousFocus.value : previousOwner.value
  if (target?.isConnected) target.focus()
}

function scheduleRestoreFocus() {
  if (focusTimer !== null) clearTimeout(focusTimer)
  focusTimer = setTimeout(() => {
    focusTimer = null
    restoreFocus()
    previousFocus.value = null
    previousOwner.value = null
  }, 0)
}

async function prepare(refresh = false) {
  const reference = props.reference
  if (!reference || !props.catalog || busy.value) return
  const request = ++sequence
  loading.value = true
  repair.value = null
  error.value = null
  try {
    const catalog = refresh ? await relay.listConnectionProfiles() : props.catalog
    if (!active || request !== sequence) return
    currentCatalog.value = catalog
    const current = catalog.referenceStates?.find(row => row.scope === reference.scope && row.target === reference.target) ?? reference
    const result = await relay.prepareConnectionReferenceRepair({
      scope: reference.scope,
      target: reference.target,
      observation: current.observation,
      expectedFiles: catalog.fingerprints,
    })
    if (!active || request !== sequence) return
    repair.value = result
    const binding = reference.scope === 'global' ? catalog.globalBindings[reference.target] : catalog.cliBindings[reference.target]
    if (!refresh || !dirty.value) {
      connectionId.value = binding?.connectionId ?? reference.connectionId
      urlId.value = binding?.baseUrlId ?? ''
      keyId.value = binding?.apiKeyId ?? ''
      authMode.value = result.reference.actualAuthMode ?? binding?.authMode ?? 'bearerToken'
    }
  } catch (caught) {
    if (active && request === sequence) {
      error.value = caught instanceof relay.RelayCommandError ? caught.message : '无法准备处理会话，请刷新列表后重新核对。'
    }
  } finally {
    if (active && request === sequence) loading.value = false
  }
}

watch(() => props.reference, async (reference, previous) => {
  if (reference) {
    savedOperation = false
    dirty.value = false
    if (!previous) {
      previousFocus.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
      previousOwner.value = previousFocus.value?.closest<HTMLElement>('[data-reference-owner]') ?? null
    }
    await prepare()
  } else {
    sequence++
    repair.value = null
    currentCatalog.value = null
    loading.value = false
    error.value = null
    dirty.value = false
    await nextTick()
    restoreFocus()
  }
}, { immediate: true })

function close() {
  if (busy.value) return
  sequence++
  repair.value = null
  currentCatalog.value = null
  emit('close')
}

async function save() {
  const prepared = repair.value
  const reference = props.reference
  if (!prepared || !reference || !canSave.value || busy.value || loading.value) return
  const request = ++sequence
  busy.value = true
  error.value = null
  try {
    const result = prepared.canClear
      ? await relay.clearMissingConnectionReference(prepared.repairToken)
      : await relay.rebindConnectionReference({
          repairToken: prepared.repairToken,
          connectionId: connectionId.value,
          baseUrlId: urlId.value,
          apiKeyId: keyId.value,
          authMode: reference.scope === 'cli' ? authMode.value : null,
        })
    if (active && request === sequence) {
      repair.value = null
      savedOperation = true
      emit('saved', result)
      emit('close')
    }
  } catch (caught) {
    if (active && request === sequence) {
      repair.value = null
      error.value = caught instanceof relay.RelayCommandError ? `${caught.message} 请重新核对后再处理。` : '处理未完成，请刷新列表并重新核对。'
    }
  } finally {
    if (active) busy.value = false
  }
}

onBeforeUnmount(() => {
  active = false
  sequence++
  if (focusTimer !== null) clearTimeout(focusTimer)
  repair.value = null
  currentCatalog.value = null
  previousFocus.value = null
  previousOwner.value = null
})
</script>

<template>
  <ElDialog
    class="reference-repair-dialog"
    :model-value="Boolean(reference)"
    :title="`处理关联 · ${reference?.target ?? ''}`"
    width="min(38rem, calc(100vw - 2rem))"
    top="min(5vh, 2rem)"
    :close-on-click-modal="false"
    :close-on-press-escape="!busy"
    :show-close="!busy"
    destroy-on-close
    @open-auto-focus="scheduleSafeFocus"
    @opened="scheduleSafeFocus"
    @closed="scheduleRestoreFocus"
    @update:model-value="value => { if (!value) close() }"
  >
    <div v-if="reference" class="repair-body" :aria-busy="loading || busy">
      <div v-if="loading" class="repair-loading" role="status">
        正在核对当前配置…
      </div>

      <div v-if="error" role="alert" class="repair-error">
        {{ error }}
      </div>

      <template v-if="repair">
        <section class="diagnosis-card" aria-label="关联核对摘要">
          <div class="diagnosis-head">
            <ElTag
              size="small"
              effect="plain"
              :type="repair.reference.status === 'missingTarget' ? 'danger' : 'warning'"
              round
            >
              {{ referenceStatusLabels[repair.reference.status] }}
            </ElTag>
            <strong class="diagnosis-target">
              {{ reference.scope === 'global' ? '全局' : 'CLI' }}：<code class="mono">{{ reference.target }}</code>
            </strong>
          </div>

          <ul v-if="repair.reference.reasons.length" class="diagnosis-reasons">
            <li v-for="reason in repair.reference.reasons" :key="reason">
              {{ referenceReason(reason) }}
            </li>
          </ul>

          <div v-if="reference.scope === 'cli' && repair.canRebind" class="mode-compare">
            <span class="mode-pill">登记方式：<strong>{{ modeLabel(registeredBinding?.authMode) }}</strong></span>
            <span class="mode-arrow" aria-hidden="true">→</span>
            <span class="mode-pill mode-pill--actual">实际方式：<strong>{{ modeLabel(repair.reference.actualAuthMode) }}</strong></span>
          </div>
        </section>

        <div v-if="repair.canClear" class="impact-notice">
          仅移除这条关联记录，保留连接档案、地址、Key、配置文件及环境变量。操作前自动创建备份。
        </div>

        <template v-else-if="repair.canRebind">
          <div class="repair-fields">
            <label class="repair-field">
              <span>连接档案</span>
              <ElSelect
                v-model="connectionId"
                aria-label="修复连接档案"
                placeholder="选择连接档案"
                :disabled="busy"
                @change="urlId = ''; keyId = ''; dirty = true"
              >
                <ElOption
                  v-for="profile in currentCatalog?.profiles ?? []"
                  :key="profile.id"
                  :value="profile.id"
                  :label="profile.name"
                />
              </ElSelect>
            </label>

            <label class="repair-field">
              <span>地址</span>
              <ElSelect
                v-model="urlId"
                aria-label="修复关联地址"
                :placeholder="selected ? '选择地址' : '请先选择档案'"
                :disabled="busy || !selected"
                @change="dirty = true"
              >
                <ElOption
                  v-for="url in selected?.baseUrls ?? []"
                  :key="url.id"
                  :value="url.id"
                  :label="`${url.name} · ${url.url}`"
                />
              </ElSelect>
            </label>

            <label class="repair-field">
              <span>Key</span>
              <ElSelect
                v-model="keyId"
                aria-label="修复关联 Key"
                :placeholder="selected ? '选择 Key' : '请先选择档案'"
                :disabled="busy || !selected"
                @change="dirty = true"
              >
                <ElOption
                  v-for="key in selected?.apiKeys ?? []"
                  :key="key.id"
                  :value="key.id"
                  :label="key.name"
                />
              </ElSelect>
            </label>

            <label v-if="reference.scope === 'cli'" class="repair-field">
              <span>认证方式</span>
              <ProfileAuthModeSelect
                v-model="authMode"
                label="修复认证方式"
                :disabled="busy"
                @update:model-value="dirty = true"
              />
            </label>
          </div>

          <div class="impact-notice">
            <p>确认后按所选档案更新当前入口的地址和凭据，保留其他入口及自定义配置。操作前自动备份；配置再次变化时停止处理。</p>
            <p v-if="reference.scope === 'cli'">
              {{ authMode === 'bearerToken' ? 'Token 将写入当前 Profile 和备份；请重新启动 Codex。' : 'Key 将保存到专用用户环境变量，旧变量保留；请刷新终端环境后重新启动 Codex。' }}
            </p>
            <p v-else>当前生效的全局入口会同时更新认证，请重新启动 Codex。</p>
          </div>
        </template>
      </template>
    </div>

    <template #footer>
      <div class="repair-footer">
        <ElButton ref="safeAction" native-type="button" :disabled="busy" @click="close">保留现状</ElButton>
        <ElButton v-if="error" native-type="button" :disabled="busy || loading" @click="prepare(true)">重新核对</ElButton>
        <ElButton
          v-if="repair"
          type="primary"
          native-type="button"
          :loading="busy"
          :disabled="loading || busy || !canSave"
          :aria-label="`${repair.canClear ? '确认清理' : '确认重新关联'} ${reference?.target ?? ''}`"
          @click="save"
        >
          {{ repair.canClear ? '确认清理记录' : '确认重新关联' }}
        </ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
:global(.reference-repair-dialog) {
  display: flex;
  flex-direction: column;
  max-height: calc(100dvh - 4rem);
}

:global(.reference-repair-dialog .el-dialog__body) {
  min-height: 0;
  overflow-y: auto;
}

:global(.reference-repair-dialog .el-dialog__footer) {
  flex-shrink: 0;
}

.repair-body {
  display: grid;
  gap: 0.8rem;
  overflow-wrap: anywhere;
}

.repair-loading {
  padding: 0.75rem;
  border-radius: var(--radius-md);
  border: 1px dashed var(--border);
  background: var(--surface-muted);
  color: var(--text-secondary);
  font-size: 0.84rem;
}

.repair-error {
  padding: 0.6rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 0.83rem;
  line-height: 1.5;
}

.diagnosis-card {
  display: grid;
  gap: 0.5rem;
  padding: 0.7rem 0.85rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--warning-border);
  background: var(--warning-soft);
}

.diagnosis-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.diagnosis-target {
  font-size: 0.86rem;
  font-weight: 600;
  color: var(--text-primary);
}

.diagnosis-reasons {
  margin: 0;
  padding-left: 1.15rem;
  display: grid;
  gap: 0.2rem;
  font-size: 0.82rem;
  color: var(--text-secondary);
  line-height: 1.5;
}

.mode-compare {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
  padding-top: 0.35rem;
  border-top: 1px dashed var(--warning-border);
  font-size: 0.8rem;
}

.mode-pill {
  padding: 0.16rem 0.5rem;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text-secondary);
}

.mode-pill strong {
  color: var(--text-primary);
}

.mode-pill--actual {
  border-color: var(--warning-border);
}

.mode-arrow {
  color: var(--text-tertiary);
  font-weight: 600;
}

.repair-fields {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.7rem 0.75rem;
}

.repair-field {
  display: grid;
  gap: 0.3rem;
  min-width: 0;
  font-size: 0.83rem;
  font-weight: 600;
  color: var(--text-primary);
}

.impact-notice {
  display: grid;
  gap: 0.3rem;
  padding: 0.6rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
  color: var(--text-secondary);
  font-size: 0.8rem;
  line-height: 1.55;
}

.impact-notice p {
  margin: 0;
}

.repair-footer {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.5rem;
}

@media (max-width: 620px) {
  .repair-fields {
    grid-template-columns: 1fr;
  }
}
</style>
