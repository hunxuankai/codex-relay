import type { FileSetFingerprint, ProviderApiKeyDraft, ProviderApiKeySummary, ProviderBaseUrlDraft, ProviderBaseUrlSummary } from './provider'

export interface ConnectionBinding {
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

export interface ConnectionList {
  profiles: readonly ConnectionProfile[]
  globalBindings: Readonly<Record<string, ConnectionBinding>>
  cliBindings: Readonly<Record<string, ConnectionBinding>>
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
