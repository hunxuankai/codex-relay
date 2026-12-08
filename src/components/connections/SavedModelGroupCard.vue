<script setup lang="ts">
import { shallowRef, watch, type DeepReadonly } from 'vue'
import { ElButton, ElCard, ElOption, ElSelect, ElTag } from 'element-plus'
import type { SavedModelGroup } from '../../types/modelGroups'
const props = defineProps<{ group: DeepReadonly<SavedModelGroup> }>()
const emit = defineEmits<{ copy: [name: string, model: string] }>()
const model = shallowRef('')
watch(() => props.group, group => { if (!group.models.includes(model.value)) model.value = group.initialModel }, { immediate: true })
</script>
<template>
  <ElCard class="saved-model-group" shadow="never">
    <header><h3>{{ group.profileName }}</h3><ElTag :type="group.stale ? 'warning' : 'success'">{{ group.stale ? '需要重新获取或核对配置' : '已应用' }}</ElTag></header>
    <p>Key：{{ group.keyName ?? '尚未关联' }} · {{ group.models.length }} 个模型</p>
    <p class="help">认证方式：{{ group.authMode === 'envKey' ? 'Windows 用户环境变量' : '配置内 Token' }}</p>
    <p class="help">上次获取：{{ group.fetchedAt }}。更换源地址或 Key 值后，请重新获取。</p>
    <div class="saved-actions"><ElSelect v-model="model" filterable :disabled="group.stale" :aria-label="`选择 ${group.profileName} 的命令模型`"><ElOption v-for="item in group.models" :key="item" :value="item" :label="item" /></ElSelect><ElButton native-type="button" type="primary" plain :disabled="group.stale || !model" :aria-label="`复制分组 ${group.profileName} 的启动命令`" @click="emit('copy', group.profileName, model)">复制启动命令</ElButton></div>
  </ElCard>
</template>
<style scoped>
.saved-model-group :deep(.el-card__body) { display: grid; gap: .6rem; padding: 1rem; }
header,.saved-actions { display: flex; flex-wrap: wrap; align-items: center; gap: .6rem; }
.saved-actions :deep(.el-select) { flex: 1; min-width: 12rem; }
h3,p { margin: 0; }
.help { font-size: .875rem; color: var(--text-secondary); overflow-wrap: anywhere; }
</style>
