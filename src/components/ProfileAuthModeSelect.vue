<script setup lang="ts">
import { ElOption, ElSelect } from 'element-plus'
import type { ProfileAuthMode } from '../types/cliProfile'

defineProps<{ modelValue: ProfileAuthMode; disabled?: boolean; label?: string }>()
const emit = defineEmits<{ 'update:modelValue': [mode: ProfileAuthMode] }>()

function select(value: unknown) {
  if (value === 'envKey' || value === 'bearerToken') emit('update:modelValue', value)
}
</script>

<template>
  <ElSelect
    class="auth-mode-select"
    :model-value="modelValue"
    :disabled="disabled"
    :aria-label="label ?? '选择认证方式'"
    @update:model-value="select"
  >
    <ElOption value="bearerToken" label="配置内 Token" />
    <ElOption value="envKey" label="Windows 用户环境变量" />
  </ElSelect>
</template>

<style scoped>
.auth-mode-select {
  width: 100%;
}
</style>
