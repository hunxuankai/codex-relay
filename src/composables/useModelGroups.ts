import { onScopeDispose, readonly, shallowRef } from 'vue'
import * as relay from '../services/tauri'
import type { ModelDiscoveryBatch, ModelGroupChoice, SavedModelGroup, StartModelDiscoveryInput } from '../types/modelGroups'

export type ModelGroupsClient = Pick<typeof relay, 'startCliModelDiscovery' | 'getCliModelDiscovery' | 'cancelCliModelDiscovery' | 'listCliModelGroups' | 'prepareCliModelGroups' | 'applyCliModelGroups' | 'getCliModelGroupCommand'> & Partial<Pick<typeof relay, 'onProvidersChanged'>>

export function useModelGroups(client: ModelGroupsClient = relay, writeClipboard: (value: string) => Promise<void> = value => navigator.clipboard.writeText(value)) {
  const batch = shallowRef<ModelDiscoveryBatch | null>(null)
  const saved = shallowRef<SavedModelGroup[]>([])
  const busy = shallowRef(false)
  const error = shallowRef<string | null>(null)
  const message = shallowRef<string | null>(null)
  let active = true
  let sequence = 0
  let savedSequence = 0
  let pollSequence = 0
  let pendingRefresh = false
  let timer: ReturnType<typeof setTimeout> | undefined
  let unlisten: (() => void) | undefined
  const cancelling = shallowRef(false)
  if (client.onProvidersChanged) void client.onProvidersChanged(() => {
    if (!active) return
    if (busy.value) { pendingRefresh = true; return }
    void refreshSources()
  }).then(stop => { if (active) unlisten = stop; else stop() }).catch(() => {})

  async function refreshSources() {
    pendingRefresh = false
    await refreshSaved()
    if (active && batch.value) await poll(batch.value.id, sequence)
  }

  function report(caught: unknown) { error.value = caught instanceof relay.RelayCommandError ? caught.message : '模型分组操作失败，请重试。' }
  async function poll(id: string, request: number) {
    clearTimeout(timer)
    const polling = ++pollSequence
    try {
      const result = await client.getCliModelDiscovery(id)
      if (!active || request !== sequence || polling !== pollSequence) return
      batch.value = result.stale ? { ...result, running: false } : result
      if (result.running && !result.stale) timer = setTimeout(() => { void poll(id, request) }, 500)
    } catch (caught) { if (active && request === sequence && polling === pollSequence) { report(caught); void client.cancelCliModelDiscovery(id).catch(() => {}); if (batch.value) batch.value = { ...batch.value, stale: true, running: false } } }
  }
  async function start(input: StartModelDiscoveryInput) {
    if (busy.value || batch.value?.running || !active) return
    const request = ++sequence
    busy.value = true; error.value = null; message.value = null
    try {
      const result = await client.startCliModelDiscovery(input)
      if (!active || request !== sequence) { if (result.running) void client.cancelCliModelDiscovery(result.id).catch(() => {}); return }
      batch.value = result
      if (result.running) void poll(result.id, request)
    } catch (caught) { if (active && request === sequence) report(caught) }
    finally {
      if (active && request === sequence) {
        busy.value = false
        if (pendingRefresh) await refreshSources()
      }
    }
  }
  async function refreshSaved() {
    const request = ++savedSequence
    try { const result = await client.listCliModelGroups(); if (active && request === savedSequence) saved.value = result }
    catch (caught) { if (active && request === savedSequence) report(caught) }
  }
  async function cancel() {
    const id = batch.value?.id
    if (!id || cancelling.value) return
    cancelling.value = true
    try { await client.cancelCliModelDiscovery(id) } catch (caught) { if (active) report(caught) }
    finally { cancelling.value = false }
  }
  function clear() {
    if (batch.value?.running) void cancel()
    clearTimeout(timer); sequence++; pollSequence++; busy.value = false; batch.value = null; error.value = null
  }
  async function apply(choices: ModelGroupChoice[]) {
    const current = batch.value
    if (!active || busy.value || !current || current.running || current.stale) return false
    const request = ++sequence
    const isCurrent = () => active && request === sequence && batch.value?.id === current.id
    busy.value = true; error.value = null; savedSequence++
    try {
      const plan = await client.prepareCliModelGroups({ batchId: current.id, choices })
      if (!isCurrent()) return false
      const result = await client.applyCliModelGroups(plan.id)
      if (!isCurrent()) return false
      saved.value = result; batch.value = null
      message.value = result.some(group => group.authMode === 'envKey')
        ? '分组已应用。使用环境变量的入口需刷新终端环境；配置内 Token 可在原终端重新启动 Codex。'
        : '分组已应用，可在原终端运行复制的命令启动 Codex。'
      return true
    } catch (caught) { if (isCurrent()) report(caught); return false }
    finally {
      if (active && request === sequence) {
        busy.value = false
        if (pendingRefresh) await refreshSources()
      }
    }
  }
  async function copy(name: string, model: string) {
    error.value = null; message.value = null
    try {
      const command = await client.getCliModelGroupCommand(name, model)
      if (!active) return
      await writeClipboard(command)
      if (active) message.value = '启动命令已复制。'
    } catch (caught) { if (active) report(caught) }
  }
  onScopeDispose(() => { clear(); active = false; savedSequence++; unlisten?.() })
  return { batch: readonly(batch), saved: readonly(saved), busy: readonly(busy), cancelling: readonly(cancelling), error: readonly(error), message: readonly(message), start, cancel, clear, apply, copy, refreshSaved }
}
