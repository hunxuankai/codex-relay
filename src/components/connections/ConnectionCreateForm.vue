<script setup lang="ts">
import { computed, onScopeDispose, reactive, shallowRef } from 'vue'
import { ElButton, ElInput } from 'element-plus'
import type { CreateConnectionInput } from '../../types/connection'

const props = defineProps<{ busy: boolean }>()
const emit = defineEmits<{
  create: [draft: Omit<CreateConnectionInput, 'expectedFiles'>]
  cancel: []
}>()

const draft = reactive({
  name: '',
  baseUrlName: '主地址',
  baseUrl: '',
  apiKeyName: '主密钥',
  apiKey: '',
})
const attempted = shallowRef(false)

const urlError = computed(() => {
  const raw = draft.baseUrl.trim()
  if (!raw) return 'Base URL 为必填项。'
  try {
    const parsed = new URL(raw)
    if (!['http:', 'https:'].includes(parsed.protocol)) return 'Base URL 必须使用 HTTP 或 HTTPS。'
    return ''
  } catch {
    return '请输入有效的 HTTP(S) 地址，例如 https://api.example.test/v1。'
  }
})

const canSubmit = computed(() =>
  Boolean(
    draft.name.trim() &&
    draft.baseUrlName.trim() &&
    !urlError.value &&
    draft.apiKeyName.trim() &&
    draft.apiKey.trim(),
  ),
)

function submit() {
  if (props.busy) return
  attempted.value = true
  if (!canSubmit.value) return
  const input = {
    name: draft.name.trim(),
    baseUrlName: draft.baseUrlName.trim(),
    baseUrl: draft.baseUrl.trim(),
    apiKeyName: draft.apiKeyName.trim(),
    apiKey: draft.apiKey.trim(),
  }
  emit('create', input)
}

function cancel() {
  draft.apiKey = ''
  emit('cancel')
}

onScopeDispose(() => {
  draft.apiKey = ''
})
</script>

<template>
  <form class="connection-form" aria-label="新建连接档案" novalidate @submit.prevent="submit">
    <div class="form-head">
      <h2>新建连接档案</h2>
      <p>录入首个地址和密钥，创建后可随时追加更多命名条目。</p>
    </div>

    <div class="form-grid">
      <label class="field field--full">
        <span>档案名称</span>
        <ElInput
          v-model="draft.name"
          name="connection-name"
          placeholder="例如：主力多节点集群"
          :disabled="busy"
          maxlength="100"
        />
        <span v-if="attempted && !draft.name.trim()" class="field-error" role="alert">档案名称为必填项。</span>
      </label>

      <label class="field">
        <span>首个地址名称</span>
        <ElInput v-model="draft.baseUrlName" placeholder="例如：主地址" :disabled="busy" />
        <span v-if="attempted && !draft.baseUrlName.trim()" class="field-error" role="alert">地址名称为必填项。</span>
      </label>

      <label class="field">
        <span>Base URL</span>
        <ElInput
          v-model="draft.baseUrl"
          name="connection-url"
          type="url"
          placeholder="https://example.test/v1"
          :disabled="busy"
        />
        <span v-if="attempted && urlError" class="field-error" role="alert">{{ urlError }}</span>
      </label>

      <label class="field">
        <span>首个 Key 名称</span>
        <ElInput v-model="draft.apiKeyName" placeholder="例如：主密钥" :disabled="busy" />
        <span v-if="attempted && !draft.apiKeyName.trim()" class="field-error" role="alert">Key 名称为必填项。</span>
      </label>

      <label class="field">
        <span>API Key</span>
        <ElInput
          v-model="draft.apiKey"
          name="connection-key"
          type="password"
          show-password
          placeholder="输入 API Key"
          autocomplete="off"
          :disabled="busy"
        />
        <span v-if="attempted && !draft.apiKey.trim()" class="field-error" role="alert">API Key 为必填项。</span>
      </label>
    </div>

    <div class="connection-actions">
      <ElButton
        native-type="submit"
        type="primary"
        :loading="busy"
        :disabled="busy || !canSubmit"
        :title="!canSubmit ? '请先填齐档案名称、有效 HTTP(S) 地址与 API Key' : undefined"
      >
        创建档案
      </ElButton>
      <ElButton native-type="button" :disabled="busy" @click="cancel">取消</ElButton>
    </div>
  </form>
</template>

<style scoped>
.connection-form {
  display: grid;
  gap: 0.75rem;
  border: 1px solid var(--accent-border);
  border-radius: var(--radius-lg);
  padding: 0.9rem 1rem;
  background: var(--surface);
}

.form-head {
  display: grid;
  gap: 0.15rem;
}

.form-head h2,
.form-head p {
  margin: 0;
}

.form-head h2 {
  font-size: 0.96rem;
  font-weight: 650;
}

.form-head p {
  font-size: 0.8rem;
  color: var(--text-secondary);
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.65rem 0.75rem;
}

.field {
  display: grid;
  gap: 0.25rem;
  min-width: 0;
  font-size: 0.83rem;
  font-weight: 600;
}

.field--full {
  grid-column: 1 / -1;
}

.field-error {
  color: var(--danger);
  font-size: 0.78rem;
  font-weight: 400;
}

.connection-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}

@media (max-width: 620px) {
  .form-grid {
    grid-template-columns: 1fr;
  }
}
</style>
