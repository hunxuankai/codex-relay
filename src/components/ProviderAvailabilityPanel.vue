<script setup lang="ts">
import { computed, shallowRef, useId, watch } from 'vue'
import { ElButton, ElCheckbox, ElTag } from 'element-plus'
import type { TagProps } from 'element-plus'
import type { ProviderProfile } from '../types/provider'
import type {
  CodexTestStage,
  ProviderAvailabilityResult,
  ProviderTestKind,
  ProviderTestStatus,
} from '../types/providerAvailability'
import ProviderAvailabilityTraceDialog from './ProviderAvailabilityTraceDialog.vue'

const props = withDefaults(defineProps<{
  provider: ProviderProfile
  apiResult: ProviderAvailabilityResult | null
  codexResult: ProviderAvailabilityResult | null
  runningKind: ProviderTestKind | null
  disabled: boolean
  cancelling: boolean
  disabledReason?: string | null
  networkProxyEnabled?: boolean
}>(), {
  networkProxyEnabled: false,
})

const emit = defineEmits<{
  testApi: [useProxy: boolean]
  requestCodexTest: [useProxy: boolean]
  cancel: []
}>()

const uid = useId()
const apiHeadingId = `${uid}-api`
const codexHeadingId = `${uid}-codex`

const skipProxy = shallowRef(true)
const traceDialogOpen = shallowRef(false)
const traceDialogLoading = shallowRef(false)
const apiTrace = computed(() =>
  props.apiResult?.status === 'cancelled' ? null : props.apiResult?.trace ?? null,
)
const traceDialogMounted = computed(
  () =>
    traceDialogOpen.value ||
    traceDialogLoading.value ||
    props.runningKind === 'api' ||
    apiTrace.value !== null,
)

watch(
  () => props.provider.id,
  () => {
    traceDialogOpen.value = false
    traceDialogLoading.value = false
  },
)

watch(
  [() => props.apiResult, () => props.runningKind],
  ([result, runningKind]) => {
    if (result) {
      traceDialogLoading.value = false
      if (!result.trace || result.status === 'cancelled') traceDialogOpen.value = false
      return
    }
    if (runningKind !== 'api') {
      traceDialogLoading.value = false
      traceDialogOpen.value = false
    }
  },
)

function openTraceDialog() {
  if (apiTrace.value || props.runningKind === 'api') {
    traceDialogOpen.value = true
    if (apiTrace.value) traceDialogLoading.value = false
  }
}

function closeTraceDialog() {
  traceDialogOpen.value = false
}

function startApiTest() {
  traceDialogOpen.value = true
  traceDialogLoading.value = true
  emit('testApi', !skipProxy.value)
}

const proxyUnavailableReason = computed(() =>
  !skipProxy.value && !props.networkProxyEnabled
    ? '设置中的“网络代理”尚未启用，无法使用代理测试。'
    : null,
)

const statusPresentation: Record<
  ProviderTestStatus,
  { label: string; type: TagProps['type'] }
> = {
  passed: { label: '通过', type: 'success' },
  failed: { label: '失败', type: 'danger' },
  unsupported: { label: '不支持', type: 'warning' },
  cancelled: { label: '已取消', type: 'info' },
}

const stageLabels: Record<CodexTestStage, string> = {
  environment: '准备测试环境',
  cliDetection: '检测 CLI',
  capabilities: '能力检测',
  preflight: '安全预检',
  provider: '供应商请求',
  cleanup: '清理测试环境',
  completed: '已完成',
}

const codexStageLabel = computed(() => {
  const stage = props.codexResult?.codexDiagnostics?.stage
  return stage ? stageLabels[stage] : null
})

function statusLabel(status: ProviderTestStatus) {
  return statusPresentation[status].label
}

function statusType(status: ProviderTestStatus) {
  return statusPresentation[status].type
}

function formatDuration(durationMs: number) {
  if (durationMs < 1_000) return `${Math.max(0, Math.round(durationMs))} ms`
  return `${(durationMs / 1_000).toFixed(1)} s`
}

function formatTestedAt(testedAt: string) {
  const date = new Date(testedAt)
  if (Number.isNaN(date.getTime())) return testedAt
  return new Intl.DateTimeFormat('zh-CN', {
    dateStyle: 'short',
    timeStyle: 'medium',
  }).format(date)
}

function providerReadinessReason(provider: ProviderProfile) {
  if (!provider.isValid) return 'Provider 配置无效，无法测试。'
  if (!provider.configurationComplete) {
    return provider.disabledReason ?? 'Provider 配置不完整，无法测试。'
  }
  return null
}

function isTestDisabled(
  provider: ProviderProfile,
  disabled: boolean,
  runningKind: ProviderTestKind | null,
) {
  return disabled ||
    runningKind !== null ||
    providerReadinessReason(provider) !== null ||
    proxyUnavailableReason.value !== null
}

function blockedReason(
  provider: ProviderProfile,
  disabled: boolean,
  runningKind: ProviderTestKind | null,
  reason: string | null | undefined,
) {
  if (runningKind) return null
  if (reason) return reason
  if (disabled) return '当前有其他操作进行中，暂时不能开始测试。'
  return providerReadinessReason(provider) ?? proxyUnavailableReason.value
}
</script>

<template>
  <section class="provider-availability-panel" aria-label="Provider 可用性测试">
    <header class="availability-header">
      <div class="availability-heading">
        <h2 class="availability-title">连通性与兼容性测试</h2>
        <p class="availability-summary">仅在手动点击后发起请求，结果仅保留于当前会话，不会修改任何配置。</p>
      </div>
      <div class="availability-options">
        <ElCheckbox
          v-model="skipProxy"
          name="provider-test-skip-proxy"
          aria-label="不使用代理"
        >
          不使用代理
        </ElCheckbox>
      </div>
    </header>

    <p v-if="runningKind" class="running-status" role="status" aria-live="polite">
      正在运行{{ runningKind === 'api' ? ' API 可用性测试' : ' Codex 兼容性测试' }}，可随时取消。
    </p>
    <p
      v-if="blockedReason(provider, disabled, runningKind, disabledReason)"
      class="disabled-reason"
      role="note"
    >
      {{ blockedReason(provider, disabled, runningKind, disabledReason) }}
    </p>

    <div class="availability-test-list">
      <section class="availability-test-card" :aria-labelledby="apiHeadingId">
        <div class="test-content">
          <div class="test-copy">
            <div class="card-title-row">
              <h3 :id="apiHeadingId">API 可用性</h3>
              <ElTag type="info" effect="plain" size="small">轻量探测</ElTag>
            </div>
            <p>发送一次无工具、非流式、最多 16 个输出 token 的最小 Responses 请求，验证地址、密钥与响应格式。</p>
          </div>
          <div
            v-if="apiResult"
            class="test-result"
            :data-status="apiResult.status"
            aria-label="API 测试结果"
            aria-live="polite"
          >
            <div class="result-heading">
              <ElTag :type="statusType(apiResult.status)" effect="plain" size="small">
                {{ statusLabel(apiResult.status) }}
              </ElTag>
              <span>{{ apiResult.message }}</span>
            </div>
            <div class="result-metadata">
              <span>模型 {{ apiResult.model }}</span>
              <span>{{ formatDuration(apiResult.durationMs) }}</span>
              <span>{{ formatTestedAt(apiResult.testedAt) }}</span>
              <span v-if="apiResult.httpStatus !== null">HTTP {{ apiResult.httpStatus }}</span>
            </div>
          </div>
          <div class="test-extra-actions">
            <ElButton
              v-if="runningKind === 'api' || (apiResult?.trace && apiResult.status !== 'cancelled')"
              type="primary"
              plain
              size="small"
              native-type="button"
              :aria-label="`查看 ${provider.name} 的 API 请求与响应`"
              @click="openTraceDialog"
            >
              查看请求与响应
            </ElButton>
          </div>
        </div>
        <div class="test-cta">
          <ElButton
            v-if="runningKind === 'api'"
            type="warning"
            plain
            size="small"
            native-type="button"
            :aria-label="`取消 ${provider.name} 的 API 可用性测试`"
            :disabled="cancelling"
            :loading="cancelling"
            @click="emit('cancel')"
          >
            {{ cancelling ? '正在取消…' : '取消 API 可用性测试' }}
          </ElButton>
          <ElButton
            v-else
            type="primary"
            plain
            size="small"
            native-type="button"
            :aria-label="`测试 ${provider.name} 的 API 可用性`"
            :disabled="isTestDisabled(provider, disabled, runningKind) || cancelling"
            @click="startApiTest"
          >
            测试 API 可用性
          </ElButton>
        </div>
      </section>

      <section class="availability-test-card" :aria-labelledby="codexHeadingId">
        <div class="test-content">
          <div class="test-copy">
            <div class="card-title-row">
              <h3 :id="codexHeadingId">Codex 兼容性</h3>
              <ElTag type="warning" effect="plain" size="small">高级</ElTag>
            </div>
            <p>先检测本机 Codex 能力并运行隔离安全预检，通过后发送一次正常 Codex 回合；token 消耗和等待时间可能明显高于 API 测试。</p>
          </div>
          <div
            v-if="codexResult"
            class="test-result"
            :data-status="codexResult.status"
            aria-label="Codex 兼容性测试结果"
            aria-live="polite"
          >
            <div class="result-heading">
              <ElTag :type="statusType(codexResult.status)" effect="plain" size="small">
                {{ statusLabel(codexResult.status) }}
              </ElTag>
              <span>{{ codexResult.message }}</span>
            </div>
            <div class="result-metadata">
              <span>模型 {{ codexResult.model }}</span>
              <span>{{ formatDuration(codexResult.durationMs) }}</span>
              <span>{{ formatTestedAt(codexResult.testedAt) }}</span>
              <span v-if="codexResult.codexVersion">Codex CLI {{ codexResult.codexVersion }}</span>
              <span v-if="codexStageLabel">阶段：{{ codexStageLabel }}</span>
              <span v-if="codexResult.httpStatus !== null">HTTP {{ codexResult.httpStatus }}</span>
            </div>
            <p v-if="codexResult.codexDiagnostics?.missingCapabilities.length" class="missing-capabilities">
              缺少必要参数：{{ codexResult.codexDiagnostics.missingCapabilities.join('、') }}
            </p>
          </div>
        </div>
        <div class="test-cta">
          <ElButton
            v-if="runningKind === 'codex'"
            type="warning"
            plain
            size="small"
            native-type="button"
            :aria-label="`取消 ${provider.name} 的 Codex 兼容性测试`"
            :disabled="cancelling"
            :loading="cancelling"
            @click="emit('cancel')"
          >
            {{ cancelling ? '正在取消…' : '取消 Codex 兼容性测试' }}
          </ElButton>
          <ElButton
            v-else
            plain
            size="small"
            native-type="button"
            :aria-label="`运行 ${provider.name} 的 Codex 兼容性测试`"
            :disabled="isTestDisabled(provider, disabled, runningKind) || cancelling"
            @click="emit('requestCodexTest', !skipProxy)"
          >
            运行 Codex 兼容性测试
          </ElButton>
        </div>
      </section>
    </div>
  </section>

  <ProviderAvailabilityTraceDialog
    v-if="traceDialogMounted"
    :open="traceDialogOpen"
    :provider-name="provider.name"
    :trace="apiTrace"
    :duration-ms="apiResult?.durationMs ?? 0"
    :loading="traceDialogOpen && traceDialogLoading"
    @close="closeTraceDialog"
  />
</template>

<style scoped>
.provider-availability-panel {
  display: grid;
  gap: 0.65rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 0.78rem 0.9rem;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  min-width: 0;
}

.availability-test-list,
.test-content,
.test-copy,
.availability-heading {
  display: grid;
}

.availability-test-list {
  gap: 0.6rem;
}

.availability-heading {
  gap: 0.15rem;
}

.availability-header,
.availability-test-card,
.card-title-row,
.result-heading,
.result-metadata {
  display: flex;
  align-items: center;
}

.availability-header {
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 0.5rem 0.85rem;
}

.availability-test-card {
  justify-content: space-between;
  gap: 0.75rem;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  padding: 0.65rem 0.75rem;
  background: var(--surface-muted);
}

.availability-title,
.availability-summary,
.test-copy h3,
.test-copy p,
.running-status,
.disabled-reason,
.missing-capabilities {
  margin: 0;
}

.availability-title {
  font-size: 0.92rem;
  font-weight: 650;
  color: var(--text-primary);
}

.test-copy h3 {
  font-size: 0.88rem;
  font-weight: 650;
  color: var(--text-primary);
}

.availability-summary,
.test-copy p,
.missing-capabilities {
  font-size: 0.8rem;
  color: var(--text-secondary);
  line-height: 1.45;
}

.running-status {
  padding: 0.4rem 0.6rem;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 0.82rem;
}

.disabled-reason {
  padding: 0.4rem 0.6rem;
  border-radius: var(--radius-sm);
  background: var(--warning-soft);
  border: 1px solid var(--warning-border);
  color: var(--warning);
  font-size: 0.8rem;
}

.test-copy {
  gap: 0.25rem;
}

.test-content {
  gap: 0.5rem;
  flex: 1;
  min-width: 0;
}

.test-cta {
  flex: 0 0 auto;
}

.card-title-row,
.result-heading,
.result-metadata {
  gap: 0.45rem;
}

.test-result {
  display: grid;
  gap: 0.35rem;
  padding: 0.45rem 0.6rem;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-subtle);
  border-left-width: 3px;
  background: var(--surface);
}

.test-result[data-status='passed'] {
  border-left-color: var(--success);
}

.test-result[data-status='failed'] {
  border-left-color: var(--danger);
}

.test-result[data-status='unsupported'] {
  border-left-color: var(--warning);
}

.test-result[data-status='cancelled'] {
  border-left-color: var(--border-strong);
}

.result-heading {
  align-items: flex-start;
  font-size: 0.84rem;
}

.missing-capabilities {
  overflow-wrap: anywhere;
}

.result-metadata {
  flex-wrap: wrap;
  color: var(--text-tertiary);
  font-size: 0.76rem;
}

.test-extra-actions:empty {
  display: none;
}

@media (max-width: 760px) {
  .availability-header,
  .availability-test-card {
    align-items: stretch;
    flex-direction: column;
  }

  .test-cta :deep(.el-button) {
    width: 100%;
  }
}
</style>
