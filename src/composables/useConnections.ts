import { onScopeDispose, readonly, shallowRef } from 'vue'
import * as relay from '../services/tauri'
import type { ConnectionList } from '../types/connection'

export function useConnections(client: { listConnectionProfiles(): Promise<ConnectionList> } = relay) {
  const catalog = shallowRef<ConnectionList | null>(null)
  const loading = shallowRef(false)
  const busy = shallowRef(false)
  const error = shallowRef<string | null>(null)
  let sequence = 0
  let active = true
  let pendingRefresh = false
  let unlisten: (() => void) | undefined
  if (client === relay) void relay.onProvidersChanged(() => { if (active) void refreshCatalog(true) }).then(stop => { if (active) unlisten = stop; else stop() }).catch(() => {})
  onScopeDispose(() => { active = false; sequence++; unlisten?.() })

  function refresh() {
    return refreshCatalog(false)
  }

  async function refreshCatalog(preserveError: boolean) {
    if (!active) return
    if (busy.value) { pendingRefresh = true; return }
    pendingRefresh = false
    const request = ++sequence
    loading.value = true
    if (!preserveError) error.value = null
    try {
      const result = await client.listConnectionProfiles()
      if (active && request === sequence) catalog.value = result
    } catch (caught) {
      if (active && request === sequence) catalog.value = null
      if (active && request === sequence && (!preserveError || !error.value)) {
        error.value = caught instanceof relay.RelayCommandError ? caught.message : '无法读取连接档案。'
      }
    } finally {
      if (active && request === sequence) loading.value = false
    }
  }

  async function mutate(operation: (current: ConnectionList) => Promise<ConnectionList>) {
    if (busy.value || !catalog.value || !active) return false
    const request = ++sequence
    busy.value = true
    loading.value = false
    error.value = null
    try {
      const result = await operation(catalog.value)
      if (active && request === sequence) catalog.value = result
      return active
    } catch (caught) {
      if (active && request === sequence) error.value = caught instanceof relay.RelayCommandError ? caught.message : '连接配置未保存，请刷新后重试。'
      return false
    } finally {
      if (active) {
        busy.value = false
        if (pendingRefresh) await refreshCatalog(true)
      }
    }
  }
  function acceptSaved(result: ConnectionList) {
    if (!active || busy.value) return
    sequence++
    loading.value = false
    error.value = null
    catalog.value = result
  }
  return { catalog: readonly(catalog), loading: readonly(loading), busy: readonly(busy), error: readonly(error), refresh, mutate, acceptSaved }
}
