<script setup lang="ts">
import { nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElCard, ElTag } from 'element-plus'
import type {
  CliProfile,
  CliProfileGroup,
  KeyRestriction,
  ProfileAuthMode,
  ProfileProblem,
  VariablePresence,
} from '../types/cliProfile'
import AppIcon from './AppIcon.vue'

const props = defineProps<{
  groups: readonly CliProfileGroup[]
  editBlocked: boolean
  modelOptionsReady: boolean
  focusProfileName?: string | null
}>()

const listRoot = shallowRef<HTMLElement | null>(null)
let locationSequence = 0
let locatedProfileName: string | null = null
watch([() => props.focusProfileName, () => props.groups], async ([target], previous) => {
  const request = ++locationSequence
  if (target !== previous?.[0]) locatedProfileName = null
  if (!target || locatedProfileName === target) return
  await nextTick()
  if (request !== locationSequence) return
  const card = Array.from(listRoot.value?.querySelectorAll<HTMLElement>('[data-profile-name]') ?? [])
    .find(element => element.dataset.profileName === target)
  if (card) locatedProfileName = target
  card?.focus({ preventScroll: true })
  card?.scrollIntoView?.({ block: 'center' })
}, { immediate: true })
onBeforeUnmount(() => { locationSequence++ })

const emit = defineEmits<{
  copy: [text: string, kind: 'command' | 'variable']
  edit: [name: string, mode?: ProfileAuthMode]
  delete: [name: string]
  model: [profile: CliProfile]
}>()

const copiedKey = shallowRef<string | null>(null)
let copyTimer: ReturnType<typeof setTimeout> | null = null

function handleCopy(text: string, kind: 'command' | 'variable', key: string) {
  emit('copy', text, kind)
  copiedKey.value = key
  if (copyTimer) clearTimeout(copyTimer)
  copyTimer = setTimeout(() => {
    copiedKey.value = null
  }, 2000)
}

onBeforeUnmount(() => {
  if (copyTimer) clearTimeout(copyTimer)
})

const presence: Record<VariablePresence, string> = {
  set: '已设置',
  notDetected: '未检测到',
  unavailable: '无法检测',
}

const problemText: Record<ProfileProblem, string> = {
  invalidConfiguration: '配置无法解析，或 Profile 文件名不受支持。',
  missingProvider: '无法确定此 Profile 的自定义供应商。',
  missingEnvironmentVariable: '请在对应供应商的配置中设置有效的 env_key。',
  unsupportedAuthentication: '此认证方式或供应商地址不支持在 Relay 中管理 Key。',
}

const restrictionText: Record<KeyRestriction, string> = {
  connectionManaged: 'Key 由连接档案管理，请在下方点击“修改关联”切换 Key 并保存。',
  sharedVariable: '共享变量：',
  systemVariable: '存在同名的 Windows 系统变量，请在 Windows 中管理。',
  notDedicated: '不是受支持的专用变量。请使用独立的 *_API_KEY 或 *_TOKEN。',
  unsupportedValue: '用户变量不是受支持的普通字符串，请在 Windows 中管理。',
  environmentUnavailable: '当前无法读取或管理 Windows 用户变量。',
}
</script>

<template>
  <ul ref="listRoot" class="profile-groups" aria-label="CLI Profile 分组列表">
    <li v-for="group in groups" :key="group.id" class="profile-group-item">
      <ElCard
        class="profile-group-card"
        shadow="never"
        :aria-label="`连接档案分组：${group.name}`"
      >
        <header class="profile-group-header">
          <h2>{{ group.name }}</h2>
          <ElTag :type="group.kind === 'unavailable' ? 'warning' : 'info'" effect="plain" size="small">
            {{ group.profiles.length }} 个入口
          </ElTag>
        </header>
        <ul class="profile-list" :aria-label="`${group.name} 下的 CLI Profiles`">
          <li
            v-for="(profile, index) in group.profiles"
            :key="profile.command ?? `${profile.name}:${index}`"
          >
            <article class="profile-card" :class="{ 'profile-card--located': profile.name === focusProfileName }" :data-profile-name="profile.name" tabindex="-1" :aria-label="`CLI Profile ${profile.name || '未命名 Profile'}`">
              <header class="profile-card-header">
                <div class="profile-identity">
                  <h2>{{ profile.name || '未命名 Profile' }}</h2>
                  <ElTag v-if="profile.inheritsDefault" type="info" effect="plain" size="small">继承默认配置</ElTag>
                  <ElTag v-if="profile.problem" type="danger" effect="plain" size="small">配置异常</ElTag>
                  <span v-if="profile.providerId" class="profile-route mono">
                    {{ profile.providerId }}<template v-if="profile.host"> · {{ profile.host }}</template>
                  </span>
                  <span v-if="profile.modelSource === 'profile' && profile.model" class="profile-model mono">
                    当前模型：<code>{{ profile.model }}</code>
                  </span>
                  <template v-else-if="profile.modelSource === 'default' && profile.model">
                    <span class="profile-model mono">当前模型：<code>{{ profile.model }}</code></span>
                    <ElTag type="info" effect="plain" size="small">模型继承默认配置</ElTag>
                  </template>
                  <span v-else-if="profile.modelSource === 'unset'" class="profile-model-empty">默认模型：未设置</span>
                  <span v-else class="profile-model-empty" role="note">模型配置无法安全显示</span>
                </div>

                <div v-if="profile.command" class="command-bar">
                  <code class="profile-command">{{ profile.command }}</code>
                  <ElButton
                    native-type="button"
                    type="primary"
                    plain
                    size="small"
                    :aria-label="`复制 ${profile.name} 的启动命令`"
                    @click="handleCopy(profile.command, 'command', `cmd-${profile.name}`)"
                  >
                    <span class="btn-inner">
                      <AppIcon :name="copiedKey === `cmd-${profile.name}` ? 'check' : 'copy'" :size="13" />
                      <span>{{ copiedKey === `cmd-${profile.name}` ? '已复制' : '复制启动命令' }}</span>
                    </span>
                  </ElButton>
                </div>
              </header>

              <p v-if="profile.problem" class="profile-problem" role="note">{{ problemText[profile.problem] }}</p>

              <template v-else-if="profile.keyStatus?.authMode === 'bearerToken'">
                <div class="profile-credentials">
                  <ElTag effect="plain" size="small" type="primary">配置内 Token</ElTag>
                  <ElTag :type="profile.keyStatus.presence === 'set' ? 'success' : 'warning'" effect="plain" size="small">
                    {{ presence[profile.keyStatus.presence] }}
                  </ElTag>
                  <span class="effect-hint">原终端重启 Codex 即可生效</span>
                  <span v-if="profile.keyStatus.inherited" class="meta-chip">认证继承默认配置</span>
                </div>
                <p v-if="profile.keyStatus.presence === 'set'" class="profile-note">
                  当前 Key（配置内 Token）：<strong>{{ profile.keyStatus.matchedKeyName ?? '未能匹配已保存的 Key' }}</strong>
                </p>
                <p v-if="profile.keyStatus.restriction" class="profile-note">
                  {{ restrictionText[profile.keyStatus.restriction] }}
                </p>
              </template>

              <template v-else-if="profile.variable && profile.keyStatus">
                <div class="profile-credentials">
                  <ElTag effect="plain" size="small" type="info">环境变量</ElTag>
                  <code class="var-code">{{ profile.variable }}</code>
                  <ElTag :type="profile.keyStatus.user === 'set' ? 'success' : 'warning'" effect="plain" size="small">
                    Windows 用户变量：{{ presence[profile.keyStatus.user ?? profile.keyStatus.presence] }}
                  </ElTag>
                  <span
                    v-if="profile.keyStatus.user === 'notDetected' && profile.keyStatus.relayProcess === 'set' && profile.keyStatus.restriction !== 'systemVariable'"
                    class="meta-chip"
                  >
                    仅当前 Relay 进程可见
                  </span>
                  <span v-else class="meta-chip">
                    Relay 进程：{{ profile.keyStatus.relayProcess === 'set' ? '可见' : presence[profile.keyStatus.relayProcess ?? 'unavailable'] }}
                  </span>
                  <span class="effect-hint">修改后需刷新终端环境</span>
                </div>
                <p v-if="profile.keyStatus.user === 'set'" class="profile-note">
                  当前 Key（Windows 用户变量）：<strong>{{ profile.keyStatus.matchedUserKeyName ?? '未能匹配已保存的 Key' }}</strong>
                </p>
                <p v-if="profile.keyStatus.shadowedToken" class="profile-warning" role="note">
                  同时存在直接 Token，但 env_key 优先；变量缺失时不会回退 Token。
                </p>
                <p v-if="profile.keyStatus.restriction" class="profile-note">
                  {{ restrictionText[profile.keyStatus.restriction] }}<template v-if="profile.keyStatus.restriction === 'sharedVariable'">{{ profile.keyStatus.sharedWith.join('、') }}。编辑时将只为当前 Profile 建立独立认证。</template>
                </p>
              </template>

              <div class="profile-actions">
                <template v-if="profile.keyStatus">
                  <ElButton
                    v-if="profile.keyStatus.authMode === 'bearerToken' && !profile.keyStatus.restriction"
                    native-type="button"
                    size="small"
                    :disabled="editBlocked"
                    :title="editBlocked ? '当前有操作进行中或扫描出错，暂时无法编辑' : undefined"
                    :aria-label="`${profile.keyStatus.presence === 'set' ? '更换' : '设置'} ${profile.name} 的 Key`"
                    @click="emit('edit', profile.name)"
                  >
                    {{ profile.keyStatus.presence === 'set' ? '更换 Key' : '设置 Key' }}
                  </ElButton>
                  <ElButton
                    v-if="profile.variable && profile.keyStatus.restriction"
                    native-type="button"
                    size="small"
                    :aria-label="`复制 ${profile.name} 的变量名`"
                    @click="handleCopy(profile.variable, 'variable', `var-${profile.name}`)"
                  >
                    {{ copiedKey === `var-${profile.name}` ? '已复制变量名' : '复制变量名' }}
                  </ElButton>
                  <ElButton
                    v-if="profile.variable && (!profile.keyStatus.restriction || profile.keyStatus.restriction === 'sharedVariable')"
                    native-type="button"
                    size="small"
                    :disabled="editBlocked"
                    :aria-disabled="editBlocked"
                    :title="editBlocked ? '当前有操作进行中或扫描出错，暂时无法编辑' : undefined"
                    :aria-label="`${profile.keyStatus.user === 'set' ? '更换' : '设置'} ${profile.name} 的 Key`"
                    @click="!editBlocked && emit('edit', profile.name)"
                  >
                    {{ profile.keyStatus.user === 'set' ? '更换 Key' : '设置 Key' }}
                  </ElButton>
                  <ElButton
                    v-if="profile.keyStatus.authMode === 'envKey' && profile.keyStatus.restriction && !['connectionManaged', 'sharedVariable'].includes(profile.keyStatus.restriction)"
                    native-type="button"
                    size="small"
                    :disabled="editBlocked"
                    :aria-label="`将 ${profile.name} 改用配置内 Token`"
                    @click="emit('edit', profile.name, 'bearerToken')"
                  >
                    改用配置内 Token
                  </ElButton>
                </template>
                <ElButton
                  v-if="profile.command"
                  native-type="button"
                  size="small"
                  :disabled="editBlocked || !modelOptionsReady"
                  :title="modelOptionsReady ? undefined : '连接档案尚未加载，请刷新后重试'"
                  :aria-label="`管理 ${profile.name} 的模型候选`"
                  @click="emit('model', profile)"
                >
                  模型命令
                </ElButton>
                <ElButton
                  v-if="profile.name"
                  class="delete-profile-btn"
                  native-type="button"
                  type="danger"
                  plain
                  size="small"
                  :disabled="editBlocked"
                  :aria-label="`删除 Profile ${profile.name}`"
                  @click="emit('delete', profile.name)"
                >
                  删除
                </ElButton>
              </div>

              <slot name="connection" :profile="profile" />
            </article>
          </li>
        </ul>
      </ElCard>
    </li>
  </ul>
</template>

<style scoped>
.profile-groups {
  display: grid;
  gap: 0.7rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.profile-group-item,
.profile-list > li {
  min-width: 0;
}

.profile-group-card :deep(.el-card__body) {
  display: grid;
  gap: 0;
  padding: 0.85rem 0.95rem;
}

.profile-group-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.35rem 0.55rem;
  min-width: 0;
  padding-bottom: 0.55rem;
  border-bottom: 1px solid var(--border-subtle);
}

.profile-group-header h2 {
  margin: 0;
  font-size: 0.98rem;
  font-weight: 700;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.profile-list {
  display: grid;
  gap: 0;
  margin: 0;
  padding: 0;
  list-style: none;
}

.profile-card {
  display: grid;
  gap: 0.55rem;
  min-width: 0;
  padding: 0.65rem 0;
  border-bottom: 1px solid var(--border-subtle);
}

.profile-card--located {
  outline: 2px solid var(--el-color-primary);
  outline-offset: -2px;
}

.profile-list > li:last-child .profile-card {
  padding-bottom: 0;
  border-bottom: 0;
}

.profile-card-header,
.profile-identity,
.command-bar,
.profile-credentials,
.profile-actions,
.btn-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem 0.55rem;
  min-width: 0;
}

.profile-card-header {
  justify-content: space-between;
  padding-bottom: 0.45rem;
  border-bottom: 1px solid var(--border-subtle);
}

.profile-identity h2 {
  margin: 0;
  font-size: 0.98rem;
  font-weight: 700;
  color: var(--text-primary);
}

.profile-route {
  color: var(--text-tertiary);
  font-size: 0.78rem;
  overflow-wrap: anywhere;
}

.profile-model,
.profile-model-empty {
  color: var(--text-secondary);
  font-size: 0.8rem;
  overflow-wrap: anywhere;
}

.profile-model code {
  color: var(--text-primary);
}

.command-bar {
  padding: 0.2rem 0.25rem 0.2rem 0.55rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface-muted);
}

.profile-command {
  font-size: 0.8rem;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.var-code {
  padding: 0.1rem 0.38rem;
  border-radius: 4px;
  background: var(--surface-muted);
  border: 1px solid var(--border-subtle);
  font-size: 0.78rem;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.meta-chip,
.effect-hint {
  font-size: 0.78rem;
  color: var(--text-secondary);
}

.profile-note,
.profile-problem,
.profile-warning {
  margin: 0;
  font-size: 0.82rem;
  overflow-wrap: anywhere;
}

.profile-note {
  color: var(--text-secondary);
}

.profile-note strong {
  color: var(--text-primary);
}

.profile-problem {
  color: var(--danger);
}

.profile-warning {
  color: var(--warning);
}

.profile-actions:empty {
  display: none;
}

.profile-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

.delete-profile-btn {
  margin-left: auto;
}
</style>
