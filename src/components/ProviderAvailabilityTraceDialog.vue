<script setup lang="ts">
import { nextTick, onBeforeUnmount, shallowRef, useTemplateRef, watch } from 'vue'
import { ElButton, ElDialog } from 'element-plus'
import type { ButtonInstance } from 'element-plus'
import type { ProviderAvailabilityTrace } from '../types/providerAvailability'

const props = defineProps<{
  open: boolean
  providerName: string
  trace: ProviderAvailabilityTrace | null
  durationMs: number
  loading?: boolean
}>()

const emit = defineEmits<{
  close: []
}>()

const requestTitleId = 'provider-trace-request-title'
const responseTitleId = 'provider-trace-response-title'

const closeButton = useTemplateRef<ButtonInstance>('closeButton')
const previousFocus = shallowRef<HTMLElement | null>(null)
const copiedSection = shallowRef<'request' | 'response' | null>(null)
let focusTimer: ReturnType<typeof setTimeout> | undefined
let copyTimer: ReturnType<typeof setTimeout> | undefined
let componentActive = true

function formatDuration(durationMs: number) {
  if (durationMs < 1_000) return `${Math.max(0, Math.round(durationMs))} ms`
  return `${(durationMs / 1_000).toFixed(1)} s`
}

function focusCloseButton() {
  focusTimer = undefined
  if (!componentActive || typeof HTMLButtonElement === 'undefined') return
  const element = closeButton.value?.$el
  if (element instanceof HTMLButtonElement) element.focus()
}

function scheduleFocus() {
  if (!componentActive) return
  if (focusTimer !== undefined) clearTimeout(focusTimer)
  focusTimer = setTimeout(focusCloseButton, 0)
}

async function copyBody(section: 'request' | 'response', content: string) {
  try {
    await navigator.clipboard.writeText(content)
    copiedSection.value = section
    if (copyTimer !== undefined) clearTimeout(copyTimer)
    copyTimer = setTimeout(() => {
      copiedSection.value = null
    }, 2000)
  } catch {
    copiedSection.value = null
  }
}

onBeforeUnmount(() => {
  componentActive = false
  if (focusTimer !== undefined) clearTimeout(focusTimer)
  if (copyTimer !== undefined) clearTimeout(copyTimer)
  focusTimer = undefined
  copyTimer = undefined
  previousFocus.value = null
})

watch(
  () => props.open,
  async (open) => {
    copiedSection.value = null
    if (open) {
      previousFocus.value = document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null
      await nextTick()
      if (!componentActive || !props.open) return
      scheduleFocus()
      return
    }
    await nextTick()
    if (!componentActive) return
    if (previousFocus.value?.isConnected) previousFocus.value.focus()
    previousFocus.value = null
  },
  { immediate: true },
)

function handleModelValue(value: boolean) {
  if (!value && props.open) emit('close')
}
</script>

<template>
  <ElDialog
    class="provider-trace-dialog"
    :model-value="open"
    :title="`${providerName} 的 API 请求与响应`"
    width="min(56rem, calc(100vw - 2rem))"
    :close-on-click-modal="true"
    :close-on-press-escape="true"
    destroy-on-close
    @update:model-value="handleModelValue"
    @open-auto-focus="scheduleFocus"
    @opened="scheduleFocus"
  >
    <div class="trace-dialog-content">
      <section
        class="trace-section"
        :aria-labelledby="requestTitleId"
        :aria-busy="loading"
      >
        <div class="trace-heading">
          <div class="trace-heading-left">
            <h3 :id="requestTitleId">请求</h3>
            <span v-if="trace && !loading" class="trace-summary mono">
              {{ trace.request.method }} {{ trace.request.url }}
            </span>
            <span v-else class="trace-summary">等待测试请求</span>
          </div>
          <ElButton
            v-if="trace && !loading"
            size="small"
            text
            native-type="button"
            aria-label="复制请求正文"
            @click="copyBody('request', trace.request.body)"
          >
            {{ copiedSection === 'request' ? '已复制' : '复制' }}
          </ElButton>
        </div>
        <div v-if="loading" class="trace-loading" role="status" aria-live="polite">
          <span class="trace-loading-indicator" aria-hidden="true"></span>
          <span>正在生成请求…</span>
        </div>
        <pre v-else-if="trace" class="trace-body" aria-label="API 请求正文">{{ trace.request.body }}</pre>
        <p v-else class="trace-no-response" role="status">
          本次测试没有生成可展示的请求。
        </p>
      </section>

      <section
        class="trace-section"
        :aria-labelledby="responseTitleId"
        :aria-busy="loading"
      >
        <div class="trace-heading">
          <div class="trace-heading-left">
            <h3 :id="responseTitleId">响应</h3>
            <span class="trace-summary">
              {{ loading ? '等待测试完成' : trace ? `耗时 ${formatDuration(durationMs)}` : '无可展示响应' }}
            </span>
          </div>
          <ElButton
            v-if="trace?.response && !loading"
            size="small"
            text
            native-type="button"
            aria-label="复制响应正文"
            @click="copyBody('response', trace.response.body)"
          >
            {{ copiedSection === 'response' ? '已复制' : '复制' }}
          </ElButton>
        </div>
        <div v-if="loading" class="trace-loading" role="status" aria-live="polite">
          <span class="trace-loading-indicator" aria-hidden="true"></span>
          <span>正在等待响应…</span>
        </div>
        <template v-else-if="trace?.response">
          <p class="trace-response-status mono">HTTP {{ trace.response.status }}</p>
          <p v-if="trace.response.bodyTruncated" class="trace-truncated" role="note">
            响应正文已截断，仅显示安全上限内的内容。
          </p>
          <pre class="trace-body" aria-label="API 响应正文">{{ trace.response.body || '（空响应正文）' }}</pre>
        </template>
        <p v-else-if="trace" class="trace-no-response" role="status">
          未收到 HTTP 响应。
        </p>
        <p v-else class="trace-no-response" role="status">
          本次测试没有收到可展示的响应。
        </p>
      </section>
    </div>

    <template #footer>
      <div class="trace-dialog-actions">
        <ElButton
          ref="closeButton"
          native-type="button"
          aria-label="关闭 API 请求与响应详情"
          @click="emit('close')"
        >
          关闭
        </ElButton>
      </div>
    </template>
  </ElDialog>
</template>

<style scoped>
.trace-dialog-content,
.trace-section {
  display: grid;
  gap: 0.65rem;
}

.trace-heading,
.trace-heading-left,
.trace-dialog-actions {
  display: flex;
  align-items: center;
  gap: 0.6rem;
}

.trace-heading {
  justify-content: space-between;
}

.trace-heading-left {
  flex-wrap: wrap;
  min-width: 0;
}

.trace-dialog-actions {
  justify-content: flex-end;
}

.trace-heading h3,
.trace-response-status,
.trace-no-response,
.trace-truncated {
  margin: 0;
}

.trace-heading h3 {
  font-size: 0.94rem;
  font-weight: 650;
}

.trace-summary {
  min-width: 0;
  overflow-wrap: anywhere;
  color: var(--text-secondary);
  font-size: 0.82rem;
}

.trace-loading {
  display: flex;
  align-items: center;
  gap: 0.55rem;
  min-height: 4rem;
  border: 1px dashed var(--border-strong);
  border-radius: var(--radius-md);
  padding: 0.75rem;
  color: var(--text-secondary);
}

.trace-loading-indicator {
  width: 0.9rem;
  height: 0.9rem;
  flex: 0 0 auto;
  border: 2px solid var(--border-strong);
  border-top-color: var(--accent);
  border-radius: 50%;
  animation: trace-dialog-spin 0.8s linear infinite;
}

.trace-body {
  max-height: 17rem;
  margin: 0;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 0.7rem 0.8rem;
  background: var(--surface-muted);
  color: var(--text-primary);
  font-size: 0.8rem;
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.trace-response-status {
  color: var(--text-secondary);
  font-size: 0.82rem;
  font-weight: 600;
}

.trace-no-response,
.trace-truncated {
  font-size: 0.82rem;
  color: var(--text-secondary);
}

@keyframes trace-dialog-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 620px) {
  .trace-heading {
    align-items: flex-start;
    flex-direction: column;
  }
}
</style>
