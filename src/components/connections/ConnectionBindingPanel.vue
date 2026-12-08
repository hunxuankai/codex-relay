<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import { ElButton, ElOption, ElSelect, ElTag } from 'element-plus'
import { useConnections } from '../../composables/useConnections'
import * as relay from '../../services/tauri'
import type { ProfileAuthMode } from '../../types/cliProfile'
import AppIcon from '../AppIcon.vue'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'

const props = defineProps<{
  target: string
  kind: 'global' | 'cli'
  disabled?: boolean
  authMode?: ProfileAuthMode
}>()
const emit = defineEmits<{ saved: [] }>()

const state = useConnections()
const connectionId = shallowRef('')
const urlId = shallowRef('')
const keyId = shallowRef('')
const dirty = shallowRef(false)
const authMode = shallowRef<ProfileAuthMode>(props.authMode ?? 'bearerToken')

const selected = computed(() =>
  state.catalog.value?.profiles.find((profile) => profile.id === connectionId.value),
)
const validSelection = computed(() =>
  Boolean(
    selected.value?.baseUrls.some((item) => item.id === urlId.value) &&
    selected.value?.apiKeys.some((item) => item.id === keyId.value),
  ),
)
const saveDisabledReason = computed(() => {
  if (props.disabled || state.busy.value) return '操作进行中'
  if (!connectionId.value) return '请先选择连接档案'
  if (!urlId.value || !keyId.value) return '请同时选择地址和 Key'
  return undefined
})

watch(
  () => [props.target, props.kind],
  async () => {
    connectionId.value = ''
    urlId.value = ''
    keyId.value = ''
    dirty.value = false
    authMode.value = props.authMode ?? 'bearerToken'
    await state.refresh()
  },
  { immediate: true },
)

// 扫描结果描述当前配置；关联记录仅作回退，后台刷新不得覆盖编辑草稿。
watch([() => state.catalog.value, () => props.authMode], ([catalog]) => {
  if (dirty.value) return
  const binding = props.kind === 'global'
    ? catalog?.globalBindings[props.target]
    : catalog?.cliBindings[props.target]
  authMode.value = props.authMode ?? binding?.authMode ?? 'bearerToken'
  const profile = binding && catalog?.profiles.find((item) => item.id === binding.connectionId)
  if (binding && profile) {
    connectionId.value = binding.connectionId
    urlId.value = profile.baseUrls.some((item) => item.id === binding.baseUrlId) ? binding.baseUrlId : ''
    keyId.value = profile.apiKeys.some((item) => item.id === binding.apiKeyId) ? binding.apiKeyId : ''
  } else {
    connectionId.value = ''
    urlId.value = ''
    keyId.value = ''
  }
})

function changeConnection() {
  urlId.value = ''
  keyId.value = ''
  dirty.value = true
}

async function save() {
  if (!validSelection.value) return
  const result = await state.mutate((current) =>
    (props.kind === 'global' ? relay.bindGlobalConnection : relay.bindCliConnection)({
      target: props.target,
      connectionId: connectionId.value,
      baseUrlId: urlId.value,
      apiKeyId: keyId.value,
      ...(props.kind === 'cli' ? { authMode: authMode.value } : {}),
      expectedFiles: current.fingerprints,
    }),
  )
  if (result) {
    dirty.value = false
    emit('saved')
  }
}
</script>

<template>
  <section class="binding-panel" :aria-label="`${target} 的连接档案关联`">
    <header class="binding-header">
      <div class="binding-title-group">
        <h3>
          <AppIcon name="link" :size="14" />
          <span>关联连接档案</span>
        </h3>
        <ElTag v-if="dirty" type="warning" effect="plain" size="small" round>有未保存更改</ElTag>
        <ElTag v-else-if="selected" type="success" effect="plain" size="small" round>已关联</ElTag>
      </div>
      <ElButton
        native-type="button"
        type="primary"
        plain
        size="small"
        :title="saveDisabledReason"
        :loading="state.busy.value"
        :disabled="disabled || !validSelection"
        @click="save"
      >
        保存关联
      </ElButton>
    </header>

    <div class="binding-selectors" :class="{ 'binding-selectors--cli': kind === 'cli' }">
      <label class="binding-field">
        <span>连接档案</span>
        <ElSelect
          v-model="connectionId"
          aria-label="选择连接档案"
          placeholder="选择连接档案"
          :disabled="disabled || state.busy.value"
          @change="changeConnection"
        >
          <ElOption
            v-for="profile in state.catalog.value?.profiles ?? []"
            :key="profile.id"
            :value="profile.id"
            :label="profile.name"
          />
        </ElSelect>
      </label>
      <label class="binding-field">
        <span>Base URL</span>
        <ElSelect
          v-model="urlId"
          aria-label="选择关联地址"
          :placeholder="selected ? '选择地址' : '请先选择档案'"
          :disabled="disabled || state.busy.value || !selected"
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
      <label class="binding-field">
        <span>Key</span>
        <ElSelect
          v-model="keyId"
          aria-label="选择关联 Key"
          :placeholder="selected ? '选择 Key' : '请先选择档案'"
          :disabled="disabled || state.busy.value || !selected"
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
      <label v-if="kind === 'cli'" class="binding-field">
        <span>认证方式</span>
        <ProfileAuthModeSelect
          v-model="authMode"
          label="选择关联认证方式"
          :disabled="disabled || state.busy.value"
          @update:model-value="dirty = true"
        />
      </label>
    </div>

    <p v-if="state.error.value" class="binding-error" role="alert">{{ state.error.value }}</p>
    <p class="help">
      共享同步：修改档案中的地址或 Key 新值时，会同步更新全部明确引用该条目的配置；各入口的选择相互独立。
    </p>
    <p v-if="kind === 'cli'" class="help">
      {{
        authMode === 'bearerToken'
          ? 'Token 以明文写入当前 Profile 及其事务备份；在原终端重新启动 Codex 后生效。'
          : 'Key 写入当前 Profile 的专用用户环境变量，保存后需刷新终端环境再启动 Codex。'
      }}切换方式保留旧变量。
    </p>
  </section>
</template>

<style scoped>
.binding-panel {
  display: grid;
  gap: 0.5rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 0.7rem 0.85rem;
  background: var(--surface);
  min-width: 0;
}

.binding-header,
.binding-title-group {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.binding-header {
  justify-content: space-between;
}

h3,
p {
  margin: 0;
}

h3 {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  font-size: 0.9rem;
  font-weight: 650;
  color: var(--text-primary);
}

.binding-selectors {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  align-items: end;
  gap: 0.55rem;
}

.binding-selectors--cli {
  grid-template-columns: repeat(4, minmax(0, 1fr));
}

.binding-field {
  display: grid;
  gap: 0.25rem;
  min-width: 0;
  font-size: 0.78rem;
  font-weight: 600;
  color: var(--text-secondary);
}

.binding-error {
  color: var(--danger);
  font-size: 0.82rem;
}

.help {
  color: var(--text-secondary);
  font-size: 0.78rem;
  line-height: 1.45;
}

@media (max-width: 780px) {
  .binding-selectors--cli {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 600px) {
  .binding-selectors,
  .binding-selectors--cli {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
