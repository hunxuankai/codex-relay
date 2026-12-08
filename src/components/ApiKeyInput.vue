<script setup lang="ts">
import { computed, shallowRef, useId } from 'vue'
import { ElButton, ElInput } from 'element-plus'

const props = defineProps<{
  disabled?: boolean
  invalid?: boolean
  describedBy?: string
}>()

const model = defineModel<string>({ required: true })
const visible = shallowRef(false)
const helpId = useId()
const mergedDescribedBy = computed(() =>
  props.describedBy ? `${props.describedBy} ${helpId}` : helpId,
)
</script>

<template>
  <div class="api-key-field">
    <label class="field-label" for="provider-api-key">API Key</label>
    <div class="input-row">
      <ElInput
        id="provider-api-key"
        v-model="model"
        class="text-input"
        :type="visible ? 'text' : 'password'"
        :disabled="disabled"
        placeholder="输入 API Key"
        :aria-invalid="invalid ? 'true' : undefined"
        :aria-describedby="mergedDescribedBy"
        autocomplete="off"
        spellcheck="false"
      />
      <ElButton
        native-type="button"
        :aria-label="visible ? '隐藏 API Key' : '显示 API Key'"
        @click="visible = !visible"
      >
        {{ visible ? '隐藏' : '显示' }}
      </ElButton>
    </div>
    <p :id="helpId" class="field-help">密钥仅保存在本机明文配置文件中，不会上传到任何远端服务。</p>
  </div>
</template>

<style scoped>
.api-key-field {
  display: grid;
  gap: 0.35rem;
}

.input-row {
  display: flex;
  gap: 0.5rem;
  align-items: center;
}

.text-input {
  min-width: 0;
  flex: 1;
}

.field-label {
  font-size: 0.85rem;
  font-weight: 600;
}

.field-help {
  margin: 0;
  color: var(--text-secondary);
  font-size: 0.8rem;
  font-weight: 400;
}
</style>
