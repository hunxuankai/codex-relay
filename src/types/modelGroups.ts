import type { ProfileAuthMode } from './cliProfile'

export type ModelResultStatus = 'pending' | 'running' | 'success' | 'failed' | 'cancelled'
export interface ModelKeyResult { keyId: string; keyName: string; status: ModelResultStatus; models: string[]; message: string | null }
export interface ModelGroup { id: string; keyIds: string[]; models: string[] }
export interface ModelDiscoveryBatch {
  id: string; connectionId: string; baseUrlId: string; revision: number; fetchedAt: string
  running: boolean; stale: boolean; results: ModelKeyResult[]; groups: ModelGroup[]
}
export interface StartModelDiscoveryInput { connectionId: string; baseUrlId: string; useProxy: boolean; retryBatchId?: string }
export interface ModelGroupChoice { groupId: string; profileName: string; keyId: string; model: string; reuseExisting: boolean; authMode?: ProfileAuthMode }
export interface PrepareModelGroupsInput { batchId: string; choices: ModelGroupChoice[] }
export interface ModelGroupPlan { id: string; profileNames: string[] }
export interface SavedModelGroup {
  authMode: ProfileAuthMode
  profileName: string; connectionId: string; baseUrlId: string; keyIds: readonly string[]; models: readonly string[]
  revision: number; fetchedAt: string; initialModel: string; stale: boolean; keyName: string | null
}
export type ProfileNameStatus =
  | { kind: 'empty' }
  | { kind: 'invalid' }
  | { kind: 'duplicate' }
  | { kind: 'unmanaged' }
  | { kind: 'caseMismatch'; matchedName: string }
  | { kind: 'managed' }
  | { kind: 'new' }
