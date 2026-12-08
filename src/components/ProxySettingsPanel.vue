<script setup lang="ts">
import { computed } from 'vue'
import { ElButton, ElInput, ElSwitch } from 'element-plus'
import type { NetworkProxySettings } from '../types/settings'

const props = defineProps<{
  modelValue: NetworkProxySettings
  busy: boolean
  testing: boolean
  discovering: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: NetworkProxySettings]
  test: []
  discover: []
}>()

const trimmedUrl = computed(() => props.modelValue.url.trim())
const interactionLocked = computed(() => props.busy || props.testing || props.discovering)
const urlWarning = computed(() => {
  if (!trimmedUrl.value) return ''
  try {
    const parsed = new URL(trimmedUrl.value)
    if (!['http:', 'https:'].includes(parsed.protocol)) {
      return '代理地址必须以 http:// 或 https:// 开头。'
    }
    if (parsed.username || parsed.password) {
      return '当前仅支持无认证代理地址，请勿包含用户名或密码。'
    }
    return ''
  } catch {
    return '代理地址格式不正确，示例：http://127.0.0.1:7890。'
  }
})
</script>

<template>
  <section class="proxy-panel">
    <h2 class="proxy-title">网络代理</h2>
    <label class="setting-row">
      <span>
        <strong>启用应用内代理</strong>
        <small>用于检查更新、Provider 可用性测试（可选）和 CLI 模型获取（可选），不影响普通 Codex CLI。</small>
      </span>
      <ElSwitch
        aria-label="启用应用内代理"
        :model-value="modelValue.enabled"
        :disabled="interactionLocked"
        @change="emit('update:modelValue', { ...modelValue, enabled: Boolean($event) })"
      />
    </label>
    <label class="proxy-address">
      <span class="field-label">代理地址</span>
      <ElInput
        name="proxy-url"
        type="url"
        autocomplete="off"
        placeholder="http://127.0.0.1:7890"
        :model-value="modelValue.url"
        :disabled="interactionLocked"
        :aria-invalid="urlWarning ? 'true' : undefined"
        @update:model-value="emit('update:modelValue', { ...modelValue, url: String($event) })"
      />
      <small v-if="urlWarning" class="proxy-error" role="alert">{{ urlWarning }}</small>
      <small v-else>仅支持无认证的 HTTP/HTTPS 代理，必须包含协议；清空地址后可一键检测常用本机代理端口。</small>
    </label>
    <div class="proxy-actions">
      <ElButton
        v-if="trimmedUrl"
        data-action="test-proxy"
        type="primary"
        plain
        size="small"
        native-type="button"
        :loading="testing"
        :disabled="interactionLocked || Boolean(urlWarning)"
        :title="urlWarning || undefined"
        @click="emit('test')"
      >
        {{ testing ? '正在测试…' : '测试代理' }}
      </ElButton>
      <ElButton
        v-else
        data-action="discover-proxy"
        type="primary"
        plain
        size="small"
        native-type="button"
        :loading="discovering"
        :disabled="interactionLocked"
        @click="emit('discover')"
      >
        {{ discovering ? '正在检测…' : '一键设置本机代理' }}
      </ElButton>
    </div>
  </section>
</template>

<style scoped>
.proxy-panel,
.proxy-address {
  display: grid;
  gap: 0.65rem;
}

.proxy-panel {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 0.85rem 0.95rem;
  background: var(--surface);
}

.proxy-title {
  margin: 0;
  font-size: 0.96rem;
  font-weight: 650;
}

.field-label {
  font-size: 0.84rem;
  font-weight: 600;
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.85rem;
}

.setting-row span {
  display: grid;
  gap: 0.2rem;
}

.proxy-address :deep(.el-input) {
  width: 100%;
}

.setting-row small,
.proxy-address small {
  color: var(--text-secondary);
  font-size: 0.79rem;
}

.proxy-error {
  color: var(--danger) !important;
}

.proxy-actions {
  display: flex;
  gap: 0.6rem;
}
</style>
