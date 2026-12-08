<script setup lang="ts">
import { onScopeDispose, reactive } from 'vue'
import { ElButton, ElInput } from 'element-plus'
import type { CreateConnectionInput } from '../../types/connection'
defineProps<{ busy: boolean }>()
const emit = defineEmits<{ create: [draft: Omit<CreateConnectionInput, 'expectedFiles'>]; cancel: [] }>()
const draft = reactive({ name: '', baseUrlName: '主地址', baseUrl: '', apiKeyName: '主密钥', apiKey: '' })
function submit() {
  const input = { ...draft }
  draft.apiKey = ''
  emit('create', input)
}
function cancel() { draft.apiKey = ''; emit('cancel') }
onScopeDispose(() => { draft.apiKey = '' })
</script>
<template>
  <form class="connection-form" aria-label="新建连接档案" @submit.prevent="submit">
    <label>档案名称<ElInput v-model="draft.name" name="connection-name" :disabled="busy" maxlength="100" /></label>
    <label>地址名称<ElInput v-model="draft.baseUrlName" :disabled="busy" /></label>
    <label>Base URL<ElInput v-model="draft.baseUrl" name="connection-url" :disabled="busy" placeholder="https://example.test/v1" /></label>
    <label>Key 名称<ElInput v-model="draft.apiKeyName" :disabled="busy" /></label>
    <label>API Key<ElInput v-model="draft.apiKey" name="connection-key" type="password" show-password autocomplete="off" :disabled="busy" /></label>
    <div class="connection-actions"><ElButton native-type="button" :disabled="busy" @click="cancel">取消</ElButton><ElButton native-type="submit" type="primary" :loading="busy" :disabled="!draft.name.trim() || !draft.baseUrl.trim() || !draft.apiKey.trim()">创建档案</ElButton></div>
  </form>
</template>
<style scoped>
.connection-form { display: grid; gap: .8rem; max-width: 40rem; }
label { display: grid; gap: .3rem; }
.connection-actions { display: flex; gap: .5rem; }
</style>
