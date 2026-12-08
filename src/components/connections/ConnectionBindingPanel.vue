<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import { ElButton, ElOption, ElSelect } from 'element-plus'
import { useConnections } from '../../composables/useConnections'
import * as relay from '../../services/tauri'
import type { ProfileAuthMode } from '../../types/cliProfile'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'
const props = defineProps<{ target: string; kind: 'global' | 'cli'; disabled?: boolean; authMode?: ProfileAuthMode }>()
const emit = defineEmits<{ saved: [] }>()
const state = useConnections()
const connectionId = shallowRef('')
const urlId = shallowRef('')
const keyId = shallowRef('')
const dirty = shallowRef(false)
const authMode = shallowRef<ProfileAuthMode>(props.authMode ?? 'bearerToken')
const selected = computed(() => state.catalog.value?.profiles.find(profile => profile.id === connectionId.value))
const validSelection = computed(() => Boolean(selected.value?.baseUrls.some(item => item.id === urlId.value) && selected.value?.apiKeys.some(item => item.id === keyId.value)))
watch(() => [props.target, props.kind], async () => {
  connectionId.value = ''; urlId.value = ''; keyId.value = ''; dirty.value = false
  authMode.value = props.authMode ?? 'bearerToken'
  await state.refresh()
}, { immediate: true })
// 扫描结果描述当前配置；关联记录仅作回退，后台刷新不得覆盖编辑草稿。
watch([() => state.catalog.value, () => props.authMode], ([catalog]) => {
  if (dirty.value) return
  const binding = props.kind === 'global' ? catalog?.globalBindings[props.target] : catalog?.cliBindings[props.target]
  authMode.value = props.authMode ?? binding?.authMode ?? 'bearerToken'
  const profile = binding && catalog?.profiles.find(item => item.id === binding.connectionId)
  if (binding && profile) {
    connectionId.value = binding.connectionId
    urlId.value = profile.baseUrls.some(item => item.id === binding.baseUrlId) ? binding.baseUrlId : ''
    keyId.value = profile.apiKeys.some(item => item.id === binding.apiKeyId) ? binding.apiKeyId : ''
  } else {
    connectionId.value = ''; urlId.value = ''; keyId.value = ''
  }
})
function changeConnection() { urlId.value = ''; keyId.value = ''; dirty.value = true }
async function save() {
  if (!validSelection.value) return
  const result = await state.mutate(current => (props.kind === 'global' ? relay.bindGlobalConnection : relay.bindCliConnection)({ target: props.target, connectionId: connectionId.value, baseUrlId: urlId.value, apiKeyId: keyId.value, ...(props.kind === 'cli' ? { authMode: authMode.value } : {}), expectedFiles: current.fingerprints }))
  if (result) { dirty.value = false; emit('saved') }
}
</script>
<template>
  <section class="binding-panel" :aria-label="`${target} 的连接档案关联`">
    <h3>关联连接档案</h3>
    <div class="binding-selectors">
      <label>连接档案<ElSelect v-model="connectionId" aria-label="选择连接档案" :disabled="disabled || state.busy.value" @change="changeConnection"><ElOption v-for="profile in state.catalog.value?.profiles ?? []" :key="profile.id" :value="profile.id" :label="profile.name" /></ElSelect></label>
      <label>Base URL<ElSelect v-model="urlId" aria-label="选择关联地址" :disabled="disabled || state.busy.value" @change="dirty = true"><ElOption v-for="url in selected?.baseUrls ?? []" :key="url.id" :value="url.id" :label="`${url.name} · ${url.url}`" /></ElSelect></label>
      <label>Key<ElSelect v-model="keyId" aria-label="选择关联 Key" :disabled="disabled || state.busy.value" @change="dirty = true"><ElOption v-for="key in selected?.apiKeys ?? []" :key="key.id" :value="key.id" :label="key.name" /></ElSelect></label>
      <label v-if="kind === 'cli'">认证方式<ProfileAuthModeSelect v-model="authMode" label="选择关联认证方式" :disabled="disabled || state.busy.value" @update:model-value="dirty = true" /></label>
      <ElButton native-type="button" type="primary" plain :loading="state.busy.value" :disabled="disabled || !validSelection" @click="save">保存关联</ElButton>
    </div>
    <p v-if="state.error.value" role="alert">{{ state.error.value }}</p>
    <p class="help">修改档案中的地址或 Key 值时，会同步引用该条目的配置。各入口的选择独立保存。</p>
    <p v-if="kind === 'cli'" class="help">{{ authMode === 'bearerToken' ? 'Token 以明文写入当前 Profile 及其事务备份；在原终端重新启动 Codex 后生效。' : 'Key 写入当前 Profile 的专用用户环境变量，保存后需刷新终端环境再启动 Codex。' }}切换方式保留旧变量。</p>
  </section>
</template>
<style scoped>
.binding-panel { display: grid; gap: .5rem; border: 1px solid var(--border); border-radius: .6rem; padding: .8rem; }
h3,p { margin: 0; }
.binding-selectors { display: grid; grid-template-columns: repeat(auto-fit,minmax(9rem,1fr)); align-items: end; gap: .6rem; }
label { display: grid; gap: .25rem; min-width: 0; }
.help { color: var(--text-secondary); font-size: .875rem; }
@media(max-width: 1000px) { .binding-selectors { grid-template-columns: minmax(0,1fr); } }
</style>
