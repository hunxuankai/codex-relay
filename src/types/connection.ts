import type { FileSetFingerprint, ProviderApiKeyDraft, ProviderApiKeySummary, ProviderBaseUrlDraft, ProviderBaseUrlSummary } from './provider'
import type { ProfileAuthMode } from './cliProfile'

export interface ConnectionBinding {
  authMode?: ProfileAuthMode
  connectionId: string
  baseUrlId: string
  apiKeyId: string
  variable?: string
  profileSha256?: string
}

export interface ConnectionProfile {
  id: string
  name: string
  baseUrls: readonly ProviderBaseUrlSummary[]
  apiKeys: readonly ProviderApiKeySummary[]
  revision: number
}

export type CliModelOptionsTarget =
  | { kind: 'connectionKey'; connectionId: string; baseUrlId: string; apiKeyId: string }
  | { kind: 'profile'; profileName: string }

export interface SavedCliModelOptions {
  target: CliModelOptionsTarget
  manualModels: readonly string[]
  fetchedModels: readonly string[]
  fetchedAt?: string | null
}

export type CliModelOptionsAction = 'add' | 'remove'

export interface UpdateCliProfileModelOptionsInput {
  profileName: string
  modelId: string
  action: CliModelOptionsAction
  expectedFiles: FileSetFingerprint
}

export interface FetchCliProfileModelsInput {
  profileName: string
  useProxy: boolean
  expectedFiles: FileSetFingerprint
}

export interface ConnectionList {
  profiles: readonly ConnectionProfile[]
  globalBindings: Readonly<Record<string, ConnectionBinding>>
  cliBindings: Readonly<Record<string, ConnectionBinding>>
  modelOptions: readonly SavedCliModelOptions[]
  fingerprints: FileSetFingerprint
}

export interface CreateConnectionInput {
  name: string
  baseUrlName: string
  baseUrl: string
  apiKeyName: string
  apiKey: string
  expectedFiles: FileSetFingerprint
}

export interface BindConnectionInput {
  authMode?: ProfileAuthMode
  target: string
  connectionId: string
  baseUrlId: string
  apiKeyId: string
  expectedFiles: FileSetFingerprint
}

export interface SaveConnectionUrlsInput {
  connectionId: string
  name: string
  entries: ProviderBaseUrlDraft[]
  expectedFiles: FileSetFingerprint
}

export interface SaveConnectionKeysInput {
  connectionId: string
  entries: ProviderApiKeyDraft[]
  expectedFiles: FileSetFingerprint
}

export interface CreateCliProfileEntry {
  profileName: string
  apiKeyId: string
  authMode?: ProfileAuthMode
  model?: string
  overwriteExisting: boolean
}

export interface CreateCliProfilesInput {
  connectionId: string
  baseUrlId: string
  entries: CreateCliProfileEntry[]
  expectedFiles: FileSetFingerprint
}
