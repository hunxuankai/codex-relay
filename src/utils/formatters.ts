const OPERATION_LABELS: Readonly<Record<string, string>> = {
  switch_provider: '切换当前 Provider',
  create_provider: '新增 Provider',
  update_provider: '编辑 Provider 配置',
  delete_provider: '删除 Provider',
  save_provider_base_urls: '更新 Provider 地址列表',
  select_provider_base_url: '切换 Provider 地址',
  save_provider_api_keys: '更新 Provider 密钥列表',
  select_provider_api_key: '切换 Provider 密钥',
  update_provider_preference: '更新模型与推理强度',
  update_provider_fast: '切换 Fast 服务层',
  import_current_auth_key: '导入当前 auth.json 密钥',
  reorder_providers: '调整 Provider 顺序',
  reorder_cli_profiles: '调整 CLI Profiles 顺序',
  restore_backup: '恢复事务备份',
  create_connection_profile: '新建连接档案',
  save_connection_base_urls: '更新连接档案地址',
  save_connection_api_keys: '更新连接档案密钥',
  delete_connection_profile: '删除连接档案',
  bind_global_connection: '关联全局配置档案',
  bind_cli_connection: '关联 CLI Profile 档案',
  apply_cli_model_groups: '应用 CLI 模型分组',
  save_profile_key: '更新 CLI Profile 密钥',
}

export function formatBackupOperation(operation: string): string {
  return OPERATION_LABELS[operation] ?? operation
}

export function formatLocalDateTime(value: string | null | undefined): string {
  if (!value) return '时间未知'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return value
  const year = date.getFullYear()
  const month = String(date.getMonth() + 1).padStart(2, '0')
  const day = String(date.getDate()).padStart(2, '0')
  const hours = String(date.getHours()).padStart(2, '0')
  const minutes = String(date.getMinutes()).padStart(2, '0')
  const seconds = String(date.getSeconds()).padStart(2, '0')
  return `${year}-${month}-${day} ${hours}:${minutes}:${seconds}`
}

export function extractUrlHost(rawUrl: string): string {
  const trimmed = rawUrl.trim()
  if (!trimmed) return '未设置地址'
  try {
    const parsed = new URL(trimmed)
    const path = parsed.pathname === '/' ? '' : parsed.pathname
    return `${parsed.host}${path}`
  } catch {
    return trimmed
  }
}
