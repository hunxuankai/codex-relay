<script setup lang="ts">
import { computed, onMounted, shallowRef, watch } from 'vue'
import { ElButton, ElCheckbox, ElOption, ElSelect, ElTag } from 'element-plus'
import ModelGroupCard from './ModelGroupCard.vue'
import SavedModelGroupCard from './SavedModelGroupCard.vue'
import { useConnections } from '../../composables/useConnections'
import { useModelGroups } from '../../composables/useModelGroups'
import type { ModelGroupChoice, ModelResultStatus } from '../../types/modelGroups'
const props = withDefaults(defineProps<{ networkProxyEnabled?: boolean }>(), { networkProxyEnabled: false })
const emit = defineEmits<{ applied: [] }>()
const sources = useConnections()
const groups = useModelGroups()
const connectionId = shallowRef('')
const urlId = shallowRef('')
const useProxy = shallowRef(false)
const drafts = shallowRef<Record<string, ModelGroupChoice>>({})
const profile = computed(() => sources.catalog.value?.profiles.find(profile => profile.id === connectionId.value))
const locked = computed(() => groups.busy.value || Boolean(groups.batch.value?.running))
const choices = computed(() => groups.batch.value?.groups.map(group => drafts.value[group.id]).filter((choice): choice is ModelGroupChoice => Boolean(choice)) ?? [])
const canApply = computed(() => !locked.value && !groups.batch.value?.stale && choices.value.length > 0 && choices.value.every(choice => choice.profileName && choice.keyId && choice.model))
const labels: Record<ModelResultStatus, string> = { pending: '等待获取', running: '正在获取', success: '获取成功', failed: '获取失败', cancelled: '已取消' }
watch(() => props.networkProxyEnabled, enabled => { if (!enabled) useProxy.value = false })
watch(connectionId, () => { urlId.value = ''; drafts.value = {}; groups.clear() })
watch(urlId, () => { drafts.value = {}; groups.clear() })
watch(profile, value => { if (!value || !value.baseUrls.some(url => url.id === urlId.value)) urlId.value = '' })
watch(() => groups.batch.value, batch => {
  if (!batch || batch.running || batch.stale) return
  const next: Record<string, ModelGroupChoice> = {}
  for (const group of batch.groups) {
    const matched = groups.saved.value.find(saved => saved.connectionId === batch.connectionId && saved.baseUrlId === batch.baseUrlId && JSON.stringify(saved.models) === JSON.stringify(group.models))
    next[group.id] = drafts.value[group.id] ?? { groupId: group.id, profileName: matched?.profileName ?? `relay-${batch.connectionId.slice(0, 6)}-${batch.baseUrlId.slice(0, 6)}-${group.id.slice(0, 8)}`, keyId: '', model: '', reuseExisting: false, authMode: matched?.authMode ?? 'bearerToken' }
  }
  drafts.value = next
})
function updateDraft(draft: ModelGroupChoice) { drafts.value = { ...drafts.value, [draft.groupId]: draft } }
function start(retry = false) {
  if (!connectionId.value || !urlId.value) return
  void groups.start({ connectionId: connectionId.value, baseUrlId: urlId.value, useProxy: useProxy.value, ...(retry && groups.batch.value ? { retryBatchId: groups.batch.value.id } : {}) })
}
async function apply() { if (canApply.value && await groups.apply(choices.value)) { drafts.value = {}; emit('applied') } }
async function refresh() { await sources.refresh(); await groups.refreshSaved() }
onMounted(refresh)
</script>
<template>
  <section class="model-discovery" aria-label="模型分组与启动命令">
    <header><h2>模型分组与启动命令</h2><ElButton native-type="button" :disabled="locked" @click="refresh">刷新档案与已应用分组</ElButton></header>
    <p class="help">手选一个地址，获取档案中所有 Key 的模型列表；相同模型集合归组。这里只枚举模型，不验证每个模型能否完成 Codex 推理。</p>
    <div class="discovery-fields" :aria-busy="sources.loading.value">
      <label>连接档案<ElSelect v-model="connectionId" aria-label="选择获取模型的连接档案" :disabled="locked"><ElOption v-for="item in sources.catalog.value?.profiles ?? []" :key="item.id" :value="item.id" :label="item.name" /></ElSelect></label>
      <label>本次 Base URL<ElSelect v-model="urlId" aria-label="选择获取模型的地址" :disabled="locked"><ElOption v-for="url in profile?.baseUrls ?? []" :key="url.id" :value="url.id" :label="`${url.name} · ${url.url}`" /></ElSelect></label>
      <ElButton native-type="button" type="primary" :disabled="locked || !connectionId || !urlId || !profile?.apiKeys.length" @click="start(false)">获取所有 Key 的模型</ElButton>
    </div>
    <ElCheckbox v-model="useProxy" :disabled="locked || !networkProxyEnabled">使用已保存的 Relay 网络代理</ElCheckbox>
    <p v-if="sources.error.value || groups.error.value" role="alert">{{ groups.error.value ?? sources.error.value }}</p>
    <p v-if="groups.message.value" role="status">{{ groups.message.value }}</p>
    <template v-if="groups.batch.value">
      <div class="batch-toolbar"><span>{{ groups.batch.value.results.filter(row => row.status !== 'pending' && row.status !== 'running').length }} / {{ groups.batch.value.results.length }} 把 Key 已完成</span><ElButton v-if="groups.batch.value.running" native-type="button" :loading="groups.cancelling.value" :disabled="groups.cancelling.value" @click="groups.cancel">取消获取</ElButton><ElButton v-else-if="!groups.batch.value.stale && groups.batch.value.results.some(row => row.status === 'failed' || row.status === 'cancelled')" native-type="button" :disabled="locked" @click="start(true)">重试失败或取消项</ElButton></div>
      <p v-if="groups.batch.value.stale" role="alert">地址、Key 或配置状态已变化，本次结果已过期，请重新获取。</p>
      <ul class="key-results"><li v-for="row in groups.batch.value.results" :key="row.keyId"><strong>{{ row.keyName }}</strong><ElTag :type="row.status === 'failed' ? 'danger' : row.status === 'success' ? 'success' : 'info'">{{ labels[row.status] }}</ElTag><span>{{ row.status === 'success' ? `${row.models.length} 个模型` : row.message }}</span></li></ul>
      <template v-if="!groups.batch.value.running && !groups.batch.value.stale">
        <ModelGroupCard v-for="group in groups.batch.value.groups" :key="group.id" :models="group.models" :keys="profile?.apiKeys.filter(key => group.keyIds.includes(key.id)) ?? []" :draft="drafts[group.id]!" :busy="groups.busy.value" @change="updateDraft" />
        <p v-if="!groups.batch.value.groups.length" class="help">本次没有可应用的非空模型组。成功空列表与失败项均保留在上方。</p>
        <p v-else class="help">为各组手选 Key、模型和 Profile 名称，再统一应用。分组变化不会自动删除旧启动文件。</p>
        <ElButton v-if="groups.batch.value.groups.length" native-type="button" type="primary" :loading="groups.busy.value" :disabled="!canApply" @click="apply">应用分组</ElButton>
      </template>
    </template>
    <section v-if="groups.saved.value.length" class="saved-groups" aria-label="已应用的模型分组"><h2>已应用分组</h2><SavedModelGroupCard v-for="group in groups.saved.value" :key="group.profileName" :group="group" @copy="groups.copy" /></section>
  </section>
</template>
<style scoped>
.model-discovery,.saved-groups { display: grid; gap: .8rem; min-width: 0; }
.model-discovery { border: 1px solid var(--border); border-radius: .7rem; padding: 1rem; }
header,.batch-toolbar,.key-results li { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; }
header { justify-content: space-between; }
h2,p { margin: 0; }
.help { color: var(--text-secondary); font-size: .875rem; overflow-wrap: anywhere; }
.discovery-fields { display: grid; grid-template-columns: minmax(0,1fr) minmax(0,2fr) auto; gap: .6rem; align-items: end; }
label { display: grid; gap: .3rem; min-width: 0; }
.key-results { display: grid; gap: .4rem; padding-left: 0; list-style: none; }
@media(max-width: 1000px) { .discovery-fields { grid-template-columns: minmax(0,1fr); } }
</style>
