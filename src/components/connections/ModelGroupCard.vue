<script setup lang="ts">
import { ElCard, ElCheckbox, ElInput, ElOption, ElSelect } from 'element-plus'
import type { ModelGroupChoice } from '../../types/modelGroups'
import ProfileAuthModeSelect from '../ProfileAuthModeSelect.vue'
defineProps<{ models: readonly string[]; keys: readonly { id: string; name: string }[]; draft: ModelGroupChoice; busy: boolean }>()
const emit = defineEmits<{ change: [draft: ModelGroupChoice] }>()
</script>
<template>
  <ElCard class="model-group-card" shadow="never">
    <h3>{{ models.length }} 个模型 · {{ keys.length }} 把 Key</h3>
    <details><summary>查看该组模型列表</summary><ul><li v-for="model in models" :key="model"><code>{{ model }}</code></li></ul></details>
    <div class="group-fields">
      <label>Profile 名称<ElInput :model-value="draft.profileName" :disabled="busy" :aria-label="`分组 ${draft.groupId} 的 Profile 名称`" @update:model-value="emit('change', { ...draft, profileName: String($event), reuseExisting: false })" /></label>
      <label>使用 Key<ElSelect :model-value="draft.keyId" :disabled="busy" aria-label="选择组内 Key" placeholder="请手动选择一把 Key" @update:model-value="emit('change', { ...draft, keyId: String($event) })"><ElOption v-for="key in keys" :key="key.id" :value="key.id" :label="key.name" /></ElSelect></label>
      <label>初始模型<ElSelect :model-value="draft.model" filterable :disabled="busy" aria-label="选择分组模型" placeholder="从获取的列表选择" @update:model-value="emit('change', { ...draft, model: String($event) })"><ElOption v-for="model in models" :key="model" :value="model" :label="model" /></ElSelect></label>
      <label>认证方式<ProfileAuthModeSelect :model-value="draft.authMode ?? 'bearerToken'" label="选择分组认证方式" :disabled="busy" @update:model-value="emit('change', { ...draft, authMode: $event })" /></label>
    </div>
    <ElCheckbox :model-value="draft.reuseExisting" :disabled="busy" @update:model-value="emit('change', { ...draft, reuseExisting: Boolean($event) })">此名称是已有受管 Profile，应用时更新它</ElCheckbox>
    <p class="help">应用前不会修改配置；更新已有入口仍须勾选确认，外部同名文件不会覆盖。</p>
    <p class="help">{{ draft.authMode === 'envKey' ? '使用专用用户变量，应用后需刷新终端环境。' : 'Token 写入 Profile TOML 及敏感事务备份；可在原终端重新启动 Codex。' }}</p>
  </ElCard>
</template>
<style scoped>
.model-group-card :deep(.el-card__body) { display: grid; gap: .65rem; padding: 1rem; }
h3,p { margin: 0; }
.group-fields { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: .7rem; }
label { display: grid; gap: .3rem; min-width: 0; }
ul { max-height: 12rem; overflow: auto; overflow-wrap: anywhere; }
.help { color: var(--text-secondary); font-size: .875rem; }
@media(max-width: 1000px) { .group-fields { grid-template-columns: minmax(0,1fr); } }
</style>
