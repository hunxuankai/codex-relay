<script setup lang="ts">
import { computed, onMounted, shallowRef } from 'vue'
import { ElButton, ElCard, ElEmpty, ElInput } from 'element-plus'
import ConnectionCreateForm from '../components/connections/ConnectionCreateForm.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ProviderBaseUrlManagerDialog from '../components/ProviderBaseUrlManagerDialog.vue'
import ProviderApiKeyManagerDialog from '../components/ProviderApiKeyManagerDialog.vue'
import { useConnections } from '../composables/useConnections'
import { useProviderApiKeyManager } from '../composables/useProviderApiKeyManager'
import * as relay from '../services/tauri'
import type { ConnectionProfile, CreateConnectionInput } from '../types/connection'
import type { FileSetFingerprint, ProviderBaseUrlDraft } from '../types/provider'

const state = useConnections()
const creating = shallowRef(false)
const urlTarget = shallowRef<ConnectionProfile | null>(null)
const keyTarget = shallowRef<ConnectionProfile | null>(null)
const deleteTarget = shallowRef<ConnectionProfile | null>(null)
const renamed = shallowRef('')
let urlBaseline: FileSetFingerprint | null = null
const keyManager = useProviderApiKeyManager({
  client: {
    getProviderApiKeysForManagement: relay.getConnectionKeysForManagement,
    async saveProviderApiKeys(input) {
      await relay.saveConnectionApiKeys({ connectionId: input.providerId, entries: input.entries, expectedFiles: input.expectedFiles })
      return { providers: [], message: '档案 Key 已保存并同步全部引用。' }
    },
  },
  onSaved: async () => { await state.refresh() },
})
const busy = computed(() => state.busy.value || keyManager.busy.value || keyManager.loading.value)
onMounted(state.refresh)
async function create(input: Omit<CreateConnectionInput, 'expectedFiles'>) {
  if (await state.mutate(current => relay.createConnectionProfile({ ...input, expectedFiles: current.fingerprints }))) creating.value = false
  input.apiKey = ''
}
function openUrls(profile: ConnectionProfile) { urlTarget.value = profile; renamed.value = profile.name; urlBaseline = state.catalog.value?.fingerprints ?? null }
async function saveUrls(entries: ProviderBaseUrlDraft[]) {
  const target = urlTarget.value
  if (target && urlBaseline && await state.mutate(() => relay.saveConnectionBaseUrls({ connectionId: target.id, name: renamed.value, entries, expectedFiles: urlBaseline! }))) urlTarget.value = null
}
async function openKeys(profile: ConnectionProfile) { keyTarget.value = profile; await keyManager.load(profile.id) }
function closeKeys() { keyTarget.value = null; keyManager.clear() }
async function saveKeys() { if (await keyManager.save()) closeKeys() }
async function remove() {
  const target = deleteTarget.value
  if (target && await state.mutate(current => relay.deleteConnectionProfile(target.id, current.fingerprints))) deleteTarget.value = null
}
function references(id: string) {
  return [...Object.entries(state.catalog.value?.globalBindings ?? {}).map(([name, binding]) => ({ name: `全局配置：${name}`, binding })), ...Object.entries(state.catalog.value?.cliBindings ?? {}).map(([name, binding]) => ({ name: `CLI：${name}`, binding }))].filter(item => item.binding.connectionId === id).map(item => item.name)
}
</script>
<template>
  <main class="connections-view" aria-label="连接档案">
    <header><div><h1>连接档案</h1><p>集中管理多地址、多 Key，供全局配置和 CLI Profiles 选择关联。</p></div><div><ElButton native-type="button" :disabled="busy" @click="state.refresh">刷新</ElButton><ElButton native-type="button" type="primary" :disabled="busy" @click="creating = !creating">新建档案</ElButton></div></header>
    <p class="help">保存地址或 Key 的新值会同步全部明确引用；正在运行的终端需重新打开。被引用条目需先改选后才能删除。</p>
    <p v-if="state.error.value" role="alert">{{ state.error.value }}</p>
    <ConnectionCreateForm v-if="creating" :busy="busy" @create="create" @cancel="creating = false" />
    <p v-if="state.loading.value" role="status">正在读取连接档案…</p>
    <ElEmpty v-else-if="state.catalog.value && !state.catalog.value.profiles.length" description="还没有连接档案。" />
    <ElCard v-for="profile in state.catalog.value?.profiles ?? []" :key="profile.id" class="connection-card" shadow="never">
      <h2>{{ profile.name }}</h2>
      <p>{{ profile.baseUrls.length }} 个地址 · {{ profile.apiKeys.length }} 把 Key</p>
      <p v-if="references(profile.id).length" class="help">引用：{{ references(profile.id).join('、') }}</p>
      <div class="actions"><ElButton native-type="button" :disabled="busy" @click="openUrls(profile)">管理地址与名称</ElButton><ElButton native-type="button" :disabled="busy" @click="openKeys(profile)">管理与查看 Key</ElButton><ElButton native-type="button" type="danger" plain :disabled="busy || references(profile.id).length > 0" @click="deleteTarget = profile">删除档案</ElButton></div>
    </ElCard>
    <ProviderBaseUrlManagerDialog :open="Boolean(urlTarget)" :provider-name="urlTarget?.name ?? ''" :entries="urlTarget?.baseUrls ?? []" :selected-base-url-id="null" :external-url="null" :busy="busy" @save="saveUrls" @close="urlTarget = null"><template #before-fields><label class="rename-field">档案名称<ElInput v-model="renamed" aria-label="档案新名称" :disabled="busy" /></label></template></ProviderBaseUrlManagerDialog>
    <ProviderApiKeyManagerDialog :open="Boolean(keyTarget)" :provider-name="keyTarget?.name ?? ''" :entries="keyManager.entries.value" :selected-api-key-id="null" :api-key-status="keyManager.apiKeyStatus.value" :loading="keyManager.loading.value" :busy="keyManager.busy.value" :error-message="keyManager.error.value?.message ?? null" @replace-entries="keyManager.replaceEntries" @save="saveKeys" @close="closeKeys" />
    <ConfirmDialog :open="Boolean(deleteTarget)" title="删除连接档案" :message="`删除档案「${deleteTarget?.name ?? ''}」？此操作不会吊销远端 Key。`" confirm-label="删除档案" :busy="busy" @confirm="remove" @cancel="deleteTarget = null" />
  </main>
</template>
<style scoped>
.connections-view {
  display: grid;
  grid-auto-rows: max-content;
  align-content: start;
  gap: .8rem;
  padding: 1rem;
  overflow-y: auto;
  min-width: 0;
}
header,.actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: .5rem; }
h1,h2,p { margin: 0; }
.help,header p { color: var(--text-secondary); font-size: .875rem; overflow-wrap: anywhere; }
.connection-card :deep(.el-card__body) { display: grid; gap: .6rem; padding: 1rem; }
.actions { justify-content: start; }
.rename-field { display: grid; gap: .4rem; }
</style>
