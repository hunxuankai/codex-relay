<script setup lang="ts">
import { computed, nextTick, useTemplateRef, watch } from 'vue'
import { ElButton, ElTag } from 'element-plus'
import type { DeepReadonly } from 'vue'
import type { HealthCheck, HealthCheckActionKind, HealthReport } from '../types/health'
import { formatLocalDateTime } from '../utils/formatters'
import AppIcon from './AppIcon.vue'

const props = defineProps<{
  report: DeepReadonly<HealthReport> | null
  loading: boolean
  busy: boolean
  errorMessage: string | null
  targetCheck?: Readonly<{ id: string }> | null
}>()

const emit = defineEmits<{
  rerun: []
  openProviders: []
  action: [kind: HealthCheckActionKind]
}>()

const summaryLabel = computed(() => {
  if (props.loading && !props.report) return '检查中'
  if (props.report?.level === 'normal') return '全部正常'
  if (props.report?.level === 'warning') return '存在警告'
  if (props.report?.level === 'error') return '发现错误'
  return '尚未检查'
})

const counts = computed(() => {
  const checks = props.report?.checks ?? []
  return {
    normal: checks.filter((item) => item.level === 'normal').length,
    warning: checks.filter((item) => item.level === 'warning').length,
    error: checks.filter((item) => item.level === 'error').length,
  }
})

const attentionChecks = computed(() => {
  const checks = props.report?.checks ?? []
  const errors = checks.filter((item) => item.level === 'error')
  const warnings = checks.filter((item) => item.level === 'warning')
  return [...errors, ...warnings]
})

const normalChecks = computed(() =>
  (props.report?.checks ?? []).filter((item) => item.level === 'normal'),
)

function hasExpandedContent(check: DeepReadonly<HealthCheck>): boolean {
  return Boolean(
    check.level !== 'normal' &&
      ((check.details && check.details.length > 0) ||
        check.suggestion ||
        (check.actions && check.actions.length > 0)),
  )
}

function actionButtonType(kind: HealthCheckActionKind): 'primary' | 'warning' | 'default' {
  if (kind === 'acknowledge-external-modification') return 'warning'
  if (kind === 'open-global-config' || kind === 'open-backups') return 'primary'
  return 'default'
}

const attentionElements = useTemplateRef<HTMLElement[]>('attentionElements')
const normalElements = useTemplateRef<HTMLElement[]>('normalElements')

watch(
  () => props.targetCheck,
  async (targetCheck) => {
    if (!targetCheck) return
    await nextTick()
    const elements = [
      ...(attentionElements.value ?? []),
      ...(normalElements.value ?? []),
    ]
    const target = elements.find(
      (element) => element.dataset.checkId === targetCheck.id && element.dataset.level === 'error',
    )
    if (!target) return
    target.scrollIntoView({ block: 'center' })
    target.focus({ preventScroll: true })
  },
  { immediate: true, flush: 'post' },
)
</script>

<template>
  <section class="health-status" aria-label="自检状态">
    <header class="health-header">
      <div class="health-heading">
        <div class="title-row">
          <h1>系统自检</h1>
          <ElTag
            class="health-summary"
            :data-level="report?.level ?? 'unknown'"
            :type="report?.level === 'normal' ? 'success' : report?.level === 'warning' ? 'warning' : report?.level === 'error' ? 'danger' : 'info'"
            effect="plain"
            round
          >
            {{ summaryLabel }}
          </ElTag>
        </div>
        <p class="health-subtitle">
          仅检查本机配置格式、密钥一致性、Codex CLI、备份与开机启动，不发起任何网络请求。
        </p>
      </div>

      <div class="header-actions">
        <ElButton
          type="primary"
          native-type="button"
          aria-label="重新运行完整自检"
          :loading="busy"
          :disabled="busy"
          @click="emit('rerun')"
        >
          {{ busy ? '正在检查…' : '重新运行完整自检' }}
        </ElButton>
      </div>
    </header>

    <div v-if="report" class="summary-strip" role="status" aria-live="polite">
      <div class="metric-group">
        <span class="metric-pill metric-pill--normal">正常 {{ counts.normal }}</span>
        <span class="metric-pill metric-pill--warning">警告 {{ counts.warning }}</span>
        <span class="metric-pill metric-pill--error">错误 {{ counts.error }}</span>
      </div>
      <div class="summary-meta">
        <span>检查时间：{{ formatLocalDateTime(report.generatedAt) }}</span>
        <ElButton
          text
          size="small"
          type="primary"
          native-type="button"
          @click="emit('openProviders')"
        >
          <span class="link-inner">
            <span>如需联网测试 API / Codex 兼容性，请前往全局配置</span>
            <AppIcon name="arrow-right" :size="13" />
          </span>
        </ElButton>
      </div>
    </div>

    <p v-if="errorMessage" class="health-error" role="alert">{{ errorMessage }}</p>
    <p v-if="loading && !report" class="loading-text" role="status">正在执行启动自检…</p>

    <template v-if="report">
      <div v-if="attentionChecks.length > 0" class="health-group">
        <h2 class="health-group-title">需要关注的检查项（{{ attentionChecks.length }}）</h2>
        <ul class="health-checks health-checks--attention">
          <li
            v-for="check in attentionChecks"
            :key="check.id"
            ref="attentionElements"
            class="health-check health-check--attention"
            tabindex="-1"
            :data-check-id="check.id"
            :data-level="check.level"
            :data-targeted="check.id === targetCheck?.id && check.level === 'error' ? 'true' : undefined"
          >
            <div class="check-heading">
              <strong>{{ check.label }}</strong>
              <ElTag
                size="small"
                effect="plain"
                :type="check.level === 'warning' ? 'warning' : 'danger'"
              >
                {{ check.level === 'warning' ? '警告' : '错误' }}
              </ElTag>
            </div>
            <p class="check-message">{{ check.message }}</p>

            <template v-if="hasExpandedContent(check)">
              <ul v-if="check.details && check.details.length > 0" class="check-details">
                <li v-for="(detail, index) in check.details" :key="`${check.id}-detail-${index}`">
                  {{ detail }}
                </li>
              </ul>
              <p v-if="check.suggestion" class="check-suggestion">
                <span class="check-suggestion-label">处理建议：</span>{{ check.suggestion }}
              </p>
              <div v-if="check.actions && check.actions.length > 0" class="check-actions">
                <ElButton
                  v-for="item in check.actions"
                  :key="`${check.id}-${item.kind}`"
                  size="small"
                  plain
                  native-type="button"
                  :type="actionButtonType(item.kind)"
                  :data-action-kind="item.kind"
                  :disabled="busy"
                  :loading="busy && item.kind === 'acknowledge-external-modification'"
                  @click="emit('action', item.kind)"
                >
                  {{ item.label }}
                </ElButton>
              </div>
            </template>
          </li>
        </ul>
      </div>

      <div v-if="normalChecks.length > 0" class="health-group">
        <h2 v-if="attentionChecks.length > 0" class="health-group-title">
          正常检查项（{{ normalChecks.length }}）
        </h2>
        <ul class="health-checks">
          <li
            v-for="check in normalChecks"
            :key="check.id"
            ref="normalElements"
            class="health-check"
            tabindex="-1"
            :data-check-id="check.id"
            :data-level="check.level"
          >
            <div class="check-heading">
              <strong>{{ check.label }}</strong>
              <ElTag size="small" effect="plain" type="success">正常</ElTag>
            </div>
            <p class="check-message">{{ check.message }}</p>
          </li>
        </ul>
      </div>
    </template>
  </section>
</template>

<style scoped>
.health-status {
  display: grid;
  align-content: start;
  gap: 0.85rem;
  min-width: 0;
}

.health-header,
.title-row,
.header-actions,
.summary-strip,
.metric-group,
.summary-meta,
.check-heading,
.check-actions,
.link-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem 0.65rem;
}

.health-header,
.summary-strip,
.check-heading {
  justify-content: space-between;
}

.health-heading {
  display: grid;
  gap: 0.2rem;
  min-width: 0;
}

.health-header h1,
.health-group-title,
.health-subtitle,
.check-message,
.check-suggestion,
.loading-text,
.health-error {
  margin: 0;
}

.health-header h1 {
  font-size: 1.2rem;
  font-weight: 700;
}

.health-group {
  display: grid;
  gap: 0.5rem;
  min-width: 0;
}

.health-group-title {
  font-size: 0.82rem;
  font-weight: 650;
  color: var(--text-tertiary);
}

.health-subtitle,
.loading-text {
  color: var(--text-secondary);
  font-size: 0.83rem;
}

.summary-strip {
  padding: 0.55rem 0.8rem;
  border-radius: var(--radius-lg);
  border: 1px solid var(--border);
  background: var(--surface);
  font-size: 0.8rem;
  color: var(--text-secondary);
}

.metric-pill {
  padding: 0.14rem 0.55rem;
  border-radius: 999px;
  font-size: 0.78rem;
  font-weight: 650;
}

.metric-pill--normal {
  background: var(--success-soft);
  color: var(--success);
  border: 1px solid var(--success-border);
}

.metric-pill--warning {
  background: var(--warning-soft);
  color: var(--warning);
  border: 1px solid var(--warning-border);
}

.metric-pill--error {
  background: var(--danger-soft);
  color: var(--danger);
  border: 1px solid var(--danger-border);
}

.health-error {
  padding: 0.55rem 0.75rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--danger-border);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 0.85rem;
}

.health-checks {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(21rem, 1fr));
  grid-auto-rows: max-content;
  gap: 0.65rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.health-checks--attention {
  grid-template-columns: repeat(auto-fit, minmax(26rem, 1fr));
}

.health-check {
  display: grid;
  gap: 0.4rem;
  border: 1px solid var(--border);
  border-left-width: 3px;
  background: var(--surface);
  border-radius: var(--radius-lg);
  padding: 0.8rem 0.9rem;
  box-shadow: var(--shadow-sm);
  min-width: 0;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.health-check--attention {
  gap: 0.55rem;
}

.health-check:hover {
  border-color: var(--border-strong);
  box-shadow: var(--shadow-card-hover);
}

.health-check[data-level='normal'] {
  border-left-color: var(--success);
}

.health-check[data-level='warning'] {
  border-left-color: var(--warning);
}

.health-check[data-level='error'] {
  border-left-color: var(--danger);
}

.check-heading strong {
  font-size: 0.9rem;
  color: var(--text-primary);
}

.check-message {
  font-size: 0.83rem;
  color: var(--text-secondary);
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.check-details {
  display: grid;
  gap: 0.25rem;
  margin: 0;
  padding: 0.55rem 0.75rem 0.55rem 1.45rem;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--surface-muted);
  font-size: 0.8rem;
  color: var(--text-primary);
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.check-suggestion {
  font-size: 0.8rem;
  color: var(--text-secondary);
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.check-suggestion-label {
  font-weight: 650;
  color: var(--text-primary);
}

.check-actions {
  gap: 0.45rem;
  padding-top: 0.1rem;
}

.check-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

.health-check[data-targeted='true'] {
  outline: 2.5px solid var(--danger);
  outline-offset: 2px;
  background: var(--danger-soft);
}

@media (max-width: 620px) {
  .health-checks,
  .health-checks--attention {
    grid-template-columns: 1fr;
  }
}
</style>
