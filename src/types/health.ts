export type HealthLevel = 'normal' | 'warning' | 'error'

export type HealthCheckActionKind =
  | 'open-global-config'
  | 'open-backups'
  | 'open-settings'
  | 'open-config-directory'
  | 'acknowledge-external-modification'

export interface HealthCheckAction {
  kind: HealthCheckActionKind
  label: string
}

export interface HealthCheck {
  id: string
  label: string
  level: HealthLevel
  message: string
  details?: string[]
  suggestion?: string | null
  actions?: HealthCheckAction[]
}

export interface HealthReport {
  level: HealthLevel
  checks: HealthCheck[]
  configDirectory: string
  currentProvider: string | null
  generatedAt: string
}
