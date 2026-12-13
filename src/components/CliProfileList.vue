<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, shallowRef, watch } from 'vue'
import { ElButton, ElCard, ElOption, ElSelect, ElTag } from 'element-plus'
import type {
  CliProfile,
  CliProfileGroup,
  KeyRestriction,
  ProfileAuthMode,
  ProfileProblem,
  VariablePresence,
} from '../types/cliProfile'
import AppIcon from './AppIcon.vue'

const props = withDefaults(
  defineProps<{
    groups: readonly CliProfileGroup[]
    editBlocked: boolean
    reorderDisabled?: boolean
    filtering?: boolean
    modelOptionsReady: boolean
    focusProfileName?: string | null
  }>(),
  {
    reorderDisabled: false,
    filtering: false,
    focusProfileName: null,
  },
)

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
  openFile: [name: string]
  delete: [name: string]
  model: [profile: CliProfile]
  changeReasoningEffort: [profileName: string, reasoningEffort: string | null]
  reorderProfiles: [groupId: string, profileNames: string[]]
  reorderGroups: [groupIds: string[]]
}>()

const INHERIT_DEFAULT_EFFORT = '__inherit__'

function effortBadgeText(profile: CliProfile): string {
  if (
    (profile.reasoningEffortSource === 'profile' || profile.reasoningEffortSource === 'default')
    && profile.reasoningEffort
  ) {
    return profile.reasoningEffort
  }
  if (profile.reasoningEffortSource === 'unset') return '未设置'
  return '等级无法安全显示'
}

function effortSelectOptions(profile: CliProfile): string[] {
  const options = [...(profile.reasoningEffortOptions ?? [])]
  if (
    (profile.reasoningEffortSource === 'profile' || profile.reasoningEffortSource === 'default')
    && profile.reasoningEffort
    && !options.includes(profile.reasoningEffort)
  ) {
    options.unshift(profile.reasoningEffort)
  }
  return options
}

function currentEffortSelectValue(profile: CliProfile): string {
  if (
    (profile.reasoningEffortSource === 'profile' || profile.reasoningEffortSource === 'default')
    && profile.reasoningEffort
  ) {
    return profile.reasoningEffort
  }
  return ''
}

function handleEffortChange(profile: CliProfile, value: string | number | boolean) {
  if (props.editBlocked) return
  const next = String(value)
  if (next === INHERIT_DEFAULT_EFFORT) {
    if (profile.reasoningEffortSource === 'profile') {
      emit('changeReasoningEffort', profile.name, null)
    }
    return
  }
  if (!next) return
  if (profile.reasoningEffortSource === 'profile' && profile.reasoningEffort === next) return
  emit('changeReasoningEffort', profile.name, next)
}

const copiedKey = shallowRef<string | null>(null)
let copyTimer: ReturnType<typeof setTimeout> | null = null

const draggedGroupId = shallowRef<string | null>(null)
const dropTargetGroupId = shallowRef<string | null>(null)
const draggedProfile = shallowRef<{ groupId: string; name: string } | null>(null)
const dropTargetProfile = shallowRef<{ groupId: string; name: string } | null>(null)
const reorderAnnouncement = shallowRef('')

const reorderBlocked = computed(() => props.editBlocked || props.reorderDisabled)
const canReorderGroups = computed(
  () =>
    props.groups.length > 1
    && props.groups.every((group) => group.id !== 'associations-unavailable'),
)
const hasReorderableContent = computed(
  () =>
    canReorderGroups.value
    || props.groups.some((group) => sortableProfileNames(group).length > 1),
)

function sortableProfileNames(group: CliProfileGroup): string[] {
  return group.profiles
    .filter((profile) => profile.command !== null)
    .map((profile) => profile.name)
}

function reorderHandleTitle(label: string): string {
  if (props.filtering) return '清空筛选后可拖动或使用上下方向键调整顺序'
  if (props.editBlocked || props.reorderDisabled) return '当前有操作进行中或扫描出错，暂时无法调整顺序'
  return `拖动或使用上下方向键调整${label}顺序`
}

function resetDrag() {
  draggedGroupId.value = null
  dropTargetGroupId.value = null
  draggedProfile.value = null
  dropTargetProfile.value = null
}

function startGroupDrag(event: DragEvent, groupId: string) {
  if (reorderBlocked.value || !canReorderGroups.value) {
    event.preventDefault()
    return
  }
  draggedProfile.value = null
  dropTargetProfile.value = null
  draggedGroupId.value = groupId
  dropTargetGroupId.value = groupId
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', groupId)
  }
}

function allowGroupDrop(event: DragEvent, groupId: string) {
  if (reorderBlocked.value || !draggedGroupId.value) return
  event.preventDefault()
  dropTargetGroupId.value = groupId
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
}

function emitMovedGroupOrder(sourceGroupId: string, targetIndex: number) {
  const groupIds = props.groups.map((group) => group.id)
  const sourceIndex = groupIds.indexOf(sourceGroupId)
  if (
    sourceIndex < 0 ||
    targetIndex < 0 ||
    targetIndex >= groupIds.length ||
    sourceIndex === targetIndex
  ) {
    resetDrag()
    return
  }
  const movedGroup = props.groups[sourceIndex]
  const [movedGroupId] = groupIds.splice(sourceIndex, 1)
  if (!movedGroupId) {
    resetDrag()
    return
  }
  groupIds.splice(targetIndex, 0, movedGroupId)
  resetDrag()
  reorderAnnouncement.value = `已将分组「${movedGroup?.name ?? movedGroupId}」移动到第 ${targetIndex + 1} 位`
  emit('reorderGroups', groupIds)
}

function dropGroup(event: DragEvent, targetGroupId: string) {
  if (reorderBlocked.value || !draggedGroupId.value) {
    if (draggedGroupId.value) resetDrag()
    return
  }
  event.preventDefault()
  const sourceGroupId = draggedGroupId.value
  const targetIndex = props.groups.findIndex((group) => group.id === targetGroupId)
  if (targetIndex < 0) {
    resetDrag()
    return
  }
  emitMovedGroupOrder(sourceGroupId, targetIndex)
}

function moveGroupBy(groupId: string, offset: -1 | 1) {
  if (reorderBlocked.value || !canReorderGroups.value) return
  const sourceIndex = props.groups.findIndex((group) => group.id === groupId)
  emitMovedGroupOrder(groupId, sourceIndex + offset)
}

function startProfileDrag(event: DragEvent, groupId: string, profileName: string) {
  const group = props.groups.find((item) => item.id === groupId)
  if (reorderBlocked.value || !group || sortableProfileNames(group).length < 2) {
    event.preventDefault()
    return
  }
  event.stopPropagation()
  draggedGroupId.value = null
  dropTargetGroupId.value = null
  draggedProfile.value = { groupId, name: profileName }
  dropTargetProfile.value = { groupId, name: profileName }
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', profileName)
  }
}

function allowProfileDrop(event: DragEvent, groupId: string, profile: CliProfile) {
  if (
    reorderBlocked.value
    || !draggedProfile.value
    || draggedProfile.value.groupId !== groupId
    || !profile.command
  ) {
    return
  }
  event.preventDefault()
  event.stopPropagation()
  dropTargetProfile.value = { groupId, name: profile.name }
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
}

function emitMovedProfileOrder(groupId: string, sourceName: string, targetIndex: number) {
  const group = props.groups.find((item) => item.id === groupId)
  if (!group) {
    resetDrag()
    return
  }
  const names = sortableProfileNames(group)
  const sourceIndex = names.indexOf(sourceName)
  if (
    sourceIndex < 0 ||
    targetIndex < 0 ||
    targetIndex >= names.length ||
    sourceIndex === targetIndex
  ) {
    resetDrag()
    return
  }
  const [movedName] = names.splice(sourceIndex, 1)
  if (!movedName) {
    resetDrag()
    return
  }
  names.splice(targetIndex, 0, movedName)
  resetDrag()
  reorderAnnouncement.value = `已将「${movedName}」移动到第 ${targetIndex + 1} 位`
  emit('reorderProfiles', groupId, names)
}

function dropProfile(event: DragEvent, groupId: string, profile: CliProfile) {
  if (!draggedProfile.value || draggedProfile.value.groupId !== groupId) return
  event.preventDefault()
  event.stopPropagation()
  if (reorderBlocked.value || !profile.command) {
    resetDrag()
    return
  }
  const group = props.groups.find((item) => item.id === groupId)
  if (!group) {
    resetDrag()
    return
  }
  const targetIndex = sortableProfileNames(group).indexOf(profile.name)
  if (targetIndex < 0) {
    resetDrag()
    return
  }
  emitMovedProfileOrder(groupId, draggedProfile.value.name, targetIndex)
}

function moveProfileBy(groupId: string, profileName: string, offset: -1 | 1) {
  if (reorderBlocked.value) return
  const group = props.groups.find((item) => item.id === groupId)
  if (!group) return
  const sourceIndex = sortableProfileNames(group).indexOf(profileName)
  emitMovedProfileOrder(groupId, profileName, sourceIndex + offset)
}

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
  <div ref="listRoot" class="profile-groups-wrap">
    <p v-if="hasReorderableContent" class="reorder-hint">
      {{ filtering ? '清空筛选后可拖动左侧手柄或聚焦后按 ↑/↓ 调整顺序' : '拖动左侧手柄或聚焦后按 ↑/↓ 调整分组或组内 Profile 顺序' }}
    </p>
    <span class="sr-only" role="status" aria-live="polite">{{ reorderAnnouncement }}</span>

    <ul class="profile-groups" aria-label="CLI Profile 分组列表">
      <li
        v-for="group in groups"
        :key="group.id"
        :data-group-id="group.id"
        class="profile-group-item"
        :class="{
          'reorder-item-dragging': draggedGroupId === group.id,
          'reorder-group-drop-target': dropTargetGroupId === group.id && draggedGroupId !== group.id,
        }"
        @dragover="allowGroupDrop($event, group.id)"
        @drop="dropGroup($event, group.id)"
      >
        <ElCard
          class="profile-group-card"
          shadow="never"
          :aria-label="`连接档案分组：${group.name}`"
        >
          <header class="profile-group-header">
            <div class="group-title-wrap">
              <ElButton
                v-if="canReorderGroups"
                class="reorder-drag-handle"
                text
                size="small"
                native-type="button"
                :aria-label="`拖动分组 ${group.name} 排序`"
                :title="reorderHandleTitle(`分组「${group.name}」`)"
                :disabled="reorderBlocked"
                :draggable="!reorderBlocked"
                @dragstart="startGroupDrag($event, group.id)"
                @dragend="resetDrag"
                @keydown.up.prevent="moveGroupBy(group.id, -1)"
                @keydown.down.prevent="moveGroupBy(group.id, 1)"
                @click.prevent
              >
                <span class="drag-glyph" aria-hidden="true">⠿</span>
              </ElButton>
              <AppIcon :name="group.kind === 'connection' ? 'connections' : 'terminal'" :size="15" />
              <h2>{{ group.name }}</h2>
            </div>
            <ElTag disable-transitions :type="group.kind === 'unavailable' ? 'warning' : 'info'" effect="plain" size="small" round>
              {{ group.profiles.length }} 个入口
            </ElTag>
          </header>

          <ul class="profile-list" :aria-label="`${group.name} 下的 CLI Profiles`">
            <li
              v-for="(profile, index) in group.profiles"
              :key="profile.command ?? `${profile.name}:${index}`"
              :class="{
                'reorder-item-dragging': draggedProfile?.groupId === group.id && draggedProfile.name === profile.name,
                'reorder-profile-drop-target':
                  dropTargetProfile?.groupId === group.id
                  && dropTargetProfile.name === profile.name
                  && draggedProfile?.name !== profile.name,
              }"
              @dragover="allowProfileDrop($event, group.id, profile)"
              @drop="dropProfile($event, group.id, profile)"
            >
              <article
                class="profile-card"
                :class="{
                  'profile-card--located': profile.name === focusProfileName,
                  'profile-card--problem': Boolean(profile.problem),
                }"
                :data-profile-name="profile.name"
                tabindex="-1"
                :aria-label="`CLI Profile ${profile.name || '未命名 Profile'}`"
              >
                <header class="profile-card-header">
                  <div class="profile-identity">
                    <ElButton
                      v-if="profile.command && sortableProfileNames(group).length > 1"
                      class="reorder-drag-handle"
                      text
                      size="small"
                      native-type="button"
                      :aria-label="`拖动 ${profile.name} 排序`"
                      :title="reorderHandleTitle(`「${profile.name}」`)"
                      :disabled="reorderBlocked"
                      :draggable="!reorderBlocked"
                      @dragstart="startProfileDrag($event, group.id, profile.name)"
                      @dragend="resetDrag"
                      @keydown.up.prevent="moveProfileBy(group.id, profile.name, -1)"
                      @keydown.down.prevent="moveProfileBy(group.id, profile.name, 1)"
                      @click.prevent
                    >
                      <span class="drag-glyph" aria-hidden="true">⠿</span>
                    </ElButton>
                    <h2>{{ profile.name || '未命名 Profile' }}</h2>
                  <ElTag v-if="profile.inheritsDefault" disable-transitions type="info" effect="plain" size="small">继承默认配置</ElTag>
                  <ElTag v-if="profile.problem" disable-transitions type="danger" effect="plain" size="small">配置异常</ElTag>
                </div>

                <div v-if="profile.command" class="command-bar">
                  <code class="profile-command">{{ profile.command }}</code>
                  <ElButton
                    native-type="button"
                    :type="copiedKey === `cmd-${profile.name}` ? 'success' : 'primary'"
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

              <div class="profile-meta-strip">
                <span v-if="profile.providerId" class="meta-pill mono">
                  <AppIcon name="globe" :size="12" />
                  <span>{{ profile.providerId }}<template v-if="profile.host"> · {{ profile.host }}</template></span>
                </span>
                <span v-if="profile.modelSource === 'profile' && profile.model" class="meta-pill meta-pill--model mono">
                  当前模型：<code>{{ profile.model }}</code><span class="model-effort"> ({{ effortBadgeText(profile) }})</span>
                </span>
                <template v-else-if="profile.modelSource === 'default' && profile.model">
                  <span class="meta-pill meta-pill--model mono">
                    当前模型：<code>{{ profile.model }}</code><span class="model-effort"> ({{ effortBadgeText(profile) }})</span>
                  </span>
                  <ElTag disable-transitions type="info" effect="plain" size="small">模型继承默认配置</ElTag>
                </template>
                <span v-else-if="profile.modelSource === 'unset'" class="meta-pill meta-pill--muted">
                  默认模型：未设置<span class="model-effort"> ({{ effortBadgeText(profile) }})</span>
                </span>
                <template v-else>
                  <span class="meta-pill meta-pill--muted" role="note">模型配置无法安全显示</span>
                  <span
                    v-if="(profile.reasoningEffortSource === 'profile' || profile.reasoningEffortSource === 'default') && profile.reasoningEffort"
                    class="meta-pill mono"
                  >
                    当前等级：<code>{{ profile.reasoningEffort }}</code>
                  </span>
                  <span v-else-if="profile.reasoningEffortSource === 'unavailable'" class="meta-pill meta-pill--muted" role="note">
                    等级配置无法安全显示
                  </span>
                </template>
                <ElTag
                  v-if="profile.reasoningEffortSource === 'default' && profile.reasoningEffort"
                  disable-transitions
                  type="info"
                  effect="plain"
                  size="small"
                >
                  等级继承默认配置
                </ElTag>
              </div>

              <p v-if="profile.problem" class="profile-problem" role="note">{{ problemText[profile.problem] }}</p>

              <template v-else-if="profile.keyStatus?.authMode === 'bearerToken'">
                <div class="profile-credentials">
                  <ElTag disable-transitions effect="plain" size="small" type="primary">配置内 Token</ElTag>
                  <ElTag disable-transitions :type="profile.keyStatus.presence === 'set' ? 'success' : 'warning'" effect="plain" size="small">
                    {{ presence[profile.keyStatus.presence] }}
                  </ElTag>
                  <span v-if="profile.keyStatus.presence === 'set'" class="profile-note-inline">
                    当前 Key（配置内 Token）：<strong>{{ profile.keyStatus.matchedKeyName ?? '未能匹配已保存的 Key' }}</strong>
                  </span>
                  <span class="effect-hint">原终端重启 Codex 即可生效</span>
                  <span v-if="profile.keyStatus.inherited" class="meta-chip">认证继承默认配置</span>
                </div>
                <p v-if="profile.keyStatus.restriction" class="profile-note">
                  {{ restrictionText[profile.keyStatus.restriction] }}
                </p>
              </template>

              <template v-else-if="profile.variable && profile.keyStatus">
                <div class="profile-credentials">
                  <ElTag disable-transitions effect="plain" size="small" type="info">环境变量</ElTag>
                  <code class="var-code">{{ profile.variable }}</code>
                  <ElTag disable-transitions :type="profile.keyStatus.user === 'set' ? 'success' : 'warning'" effect="plain" size="small">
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
                <ElSelect
                  v-if="profile.command"
                  class="profile-effort-select"
                  size="small"
                  :model-value="currentEffortSelectValue(profile)"
                  :disabled="editBlocked"
                  :aria-label="`更改 ${profile.name} 的当前等级`"
                  placeholder="选择等级"
                  @change="(value) => handleEffortChange(profile, value)"
                >
                  <template #prefix>
                    <span class="effort-select-prefix">等级</span>
                  </template>
                  <ElOption
                    v-for="effort in effortSelectOptions(profile)"
                    :key="effort"
                    :label="effort"
                    :value="effort"
                  />
                  <ElOption
                    v-if="profile.reasoningEffortSource === 'profile'"
                    :value="INHERIT_DEFAULT_EFFORT"
                    label="恢复继承默认"
                  />
                </ElSelect>
                <ElButton
                  v-if="profile.command"
                  native-type="button"
                  size="small"
                  :disabled="editBlocked"
                  :title="editBlocked ? '当前有操作进行中或扫描出错，暂时无法打开' : `使用记事本打开 ${profile.name}.config.toml`"
                  :aria-label="`使用记事本打开 ${profile.name} 的配置文件`"
                  @click="emit('openFile', profile.name)"
                >
                  打开配置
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
  </div>
</template>

<style scoped>
.profile-groups-wrap {
  display: grid;
  gap: 0.55rem;
  min-width: 0;
}

.reorder-hint {
  margin: 0;
  font-size: 0.76rem;
  color: var(--text-tertiary);
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.reorder-drag-handle {
  flex: 0 0 36px;
  width: 36px;
  padding-inline: 0;
  cursor: grab;
  font-size: 1rem;
}

.drag-glyph {
  color: var(--text-tertiary);
}

.reorder-drag-handle:active {
  cursor: grabbing;
}

.reorder-item-dragging {
  opacity: 0.52;
}

.reorder-group-drop-target .profile-group-card,
.reorder-profile-drop-target .profile-card {
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 44%, transparent);
}

.profile-groups {
  display: grid;
  gap: 0.85rem;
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
  gap: 0.7rem;
  padding: 0.9rem 1rem;
}

.profile-group-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.35rem 0.65rem;
  min-width: 0;
  padding-bottom: 0.55rem;
  border-bottom: 1px solid var(--border-subtle);
}

.group-title-wrap {
  display: inline-flex;
  align-items: center;
  gap: 0.45rem;
  color: var(--accent-strong);
  min-width: 0;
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
  gap: 0.65rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.profile-card {
  display: grid;
  gap: 0.55rem;
  min-width: 0;
  padding: 0.75rem 0.85rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface-muted);
  transition: border-color var(--transition-fast), background-color var(--transition-fast);
}

.profile-card:hover {
  border-color: var(--border-strong);
}

.profile-card--problem {
  border-left: 3px solid var(--danger);
}

.profile-card--located {
  border-color: var(--accent);
  border-left: 3px solid var(--accent);
  background: var(--accent-soft);
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 26%, transparent);
}

.profile-card-header,
.profile-identity,
.command-bar,
.profile-meta-strip,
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
}

.profile-identity h2 {
  margin: 0;
  font-size: 0.98rem;
  font-weight: 700;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.command-bar {
  padding: 0.16rem 0.22rem 0.16rem 0.6rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface);
  max-width: 100%;
}

.profile-command {
  font-size: 0.8rem;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.profile-meta-strip {
  gap: 0.35rem 0.45rem;
}

.meta-pill {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
  max-width: 100%;
  padding: 0.14rem 0.48rem;
  border-radius: 5px;
  border: 1px solid var(--border-subtle);
  background: var(--surface);
  color: var(--text-secondary);
  font-size: 0.77rem;
  overflow-wrap: anywhere;
}

.meta-pill--model code {
  color: var(--text-primary);
  font-weight: 600;
}

.model-effort {
  color: var(--text-secondary);
  font-weight: 500;
}

.profile-effort-select {
  width: 9.75rem;
  flex-shrink: 0;
}

.profile-effort-select :deep(.el-select__wrapper) {
  min-height: 32px;
}

.effort-select-prefix {
  font-size: 0.76rem;
  color: var(--text-tertiary);
}

.meta-pill--muted {
  color: var(--text-tertiary);
}

.var-code {
  padding: 0.1rem 0.4rem;
  border-radius: 4px;
  background: var(--surface);
  border: 1px solid var(--border);
  font-size: 0.78rem;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.meta-chip,
.effect-hint,
.profile-note-inline {
  font-size: 0.78rem;
  color: var(--text-secondary);
  overflow-wrap: anywhere;
}

.profile-note-inline strong {
  color: var(--text-primary);
}

.profile-note,
.profile-problem,
.profile-warning {
  margin: 0;
  font-size: 0.81rem;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.profile-note {
  color: var(--text-secondary);
}

.profile-note strong {
  color: var(--text-primary);
}

.profile-problem {
  padding: 0.45rem 0.65rem;
  border-radius: var(--radius-sm);
  border: 1px solid var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
}

.profile-warning {
  padding: 0.4rem 0.6rem;
  border-radius: var(--radius-sm);
  border: 1px solid var(--warning-border);
  background: var(--warning-soft);
  color: var(--warning);
}

.profile-actions {
  padding-top: 0.15rem;
}

.profile-actions:empty {
  display: none;
}

.profile-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

.profile-actions :deep(.el-button.delete-profile-btn) {
  margin-left: auto;
}
</style>
