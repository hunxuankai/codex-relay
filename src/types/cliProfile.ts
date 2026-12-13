import type { FileSetFingerprint, ProviderApiKeySummary } from './provider'

export type ProfileAuthMode = 'envKey' | 'bearerToken'

export type ProfileModelSource = 'profile' | 'default' | 'unset' | 'unavailable'

export type ProfileProblem =
  | 'invalidConfiguration'
  | 'missingProvider'
  | 'missingEnvironmentVariable'
  | 'unsupportedAuthentication'

export type VariablePresence = 'set' | 'notDetected' | 'unavailable'

export type KeyRestriction =
  | 'connectionManaged'
  | 'sharedVariable'
  | 'systemVariable'
  | 'notDedicated'
  | 'unsupportedValue'
  | 'environmentUnavailable'

export interface ProfileKeyStatus {
  authMode: ProfileAuthMode
  presence: VariablePresence
  matchedKeyName: string | null
  inherited: boolean
  shadowedToken: boolean
  user?: VariablePresence
  relayProcess?: VariablePresence
  matchedUserKeyName?: string | null
  restriction: KeyRestriction | null
  sharedWith: readonly string[]
}

export interface CliProfile {
  name: string
  command: string | null
  model: string | null
  modelSource: ProfileModelSource
  reasoningEffort: string | null
  reasoningEffortSource: ProfileModelSource
  reasoningEffortOptions: readonly string[]
  providerId: string | null
  host: string | null
  variable: string | null
  inheritsDefault: boolean
  problem: ProfileProblem | null
  keyStatus: ProfileKeyStatus | null
}

export interface CliProfileList {
  codexHome: string
  profiles: readonly CliProfile[]
  groupOrder?: readonly string[]
  fingerprints?: FileSetFingerprint
  pendingWrite: boolean
}

export interface ReorderCliProfilesInput {
  profileNames?: string[]
  groupOrder?: string[]
  expectedFiles: FileSetFingerprint
}

export interface CliProfileGroup {
  id: string
  name: string
  kind: 'connection' | 'unlinked' | 'unavailable'
  profiles: readonly CliProfile[]
}

export interface ProfileKeyEdit {
  authMode: ProfileAuthMode
  currentAuthMode: ProfileAuthMode
  canKeepCurrentKey: boolean
  createsLocalProvider: boolean
  isolatesVariable: boolean
  profileName: string
  providerId: string
  host: string | null
  variable: string
  token: string
  replacesValue: boolean
  relayProcessHasValue: boolean
  providerKeys: readonly ProviderApiKeySummary[]
}

export interface SaveProfileKeyInput {
  profileName: string
  token: string
  newKey: string
}

export interface ApplyProfileProviderKeyInput {
  profileName: string
  token: string
  apiKeyId: string
}

export interface ProfileKeySaved {
  authMode: ProfileAuthMode
  windowsNotified: boolean
}
