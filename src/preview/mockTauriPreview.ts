/**
 * Development-only isolated preview mock for `npm run dev:frontend`.
 * Activated strictly when `import.meta.env.DEV` is true and `?preview` is present.
 * Contains ONLY synthetic `.example.test` endpoints and `test-key-*-not-real` fixtures.
 * Never imported in production builds and never touches real user directories.
 */
import type { BackupInventory } from '../types/backup'
import type { CliProfileList } from '../types/cliProfile'
import type { ConnectionList } from '../types/connection'
import type { HealthReport } from '../types/health'
import type { FileSetFingerprint, ModelCatalogItem, ProviderProfile } from '../types/provider'
import type { SettingsState } from '../types/settings'

type PreviewScenario = 'default' | 'onboarding' | 'empty' | 'error' | 'references'

interface PreviewWindow extends Window {
  __TAURI_INTERNALS__?: {
    transformCallback: (callback: (payload: unknown) => void, once?: boolean) => number
    unregisterCallback: (id: number) => void
    invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
  }
}

export function installPreviewMock(rawScenario: string, rawTheme?: string | null) {
  if (!import.meta.env.DEV) return

  const scenario: PreviewScenario =
    rawScenario === 'onboarding' || rawScenario === 'empty' || rawScenario === 'error' || rawScenario === 'references'
      ? rawScenario
      : 'default'

  if (rawTheme === 'dark' || rawTheme === 'light') {
    document.documentElement.setAttribute('data-theme', rawTheme)
  }

  let revision = 1
  const makeFingerprints = (): FileSetFingerprint => ({
    config: { exists: scenario !== 'onboarding', len: 512, modifiedUnixMillis: 1733700000000 + revision, sha256: `sha-config-${revision}` },
    auth: { exists: scenario !== 'onboarding', len: 64, modifiedUnixMillis: 1733700000000 + revision, sha256: `sha-auth-${revision}` },
    providers: { exists: scenario !== 'onboarding', len: 1024, modifiedUnixMillis: 1733700000000 + revision, sha256: `sha-prov-${revision}` },
    preferences: { exists: scenario !== 'onboarding', len: 2048, modifiedUnixMillis: 1733700000000 + revision, sha256: `sha-pref-${revision}` },
  })

  const modelCatalog: ModelCatalogItem[] = [
    { id: 'gpt-6.3-astra', reasoningEfforts: ['low', 'medium', 'high', 'xhigh', 'max'], defaultReasoningEffort: 'low', supportsFast: true },
    { id: 'gpt-6.2-astra', reasoningEfforts: ['low', 'medium', 'high', 'xhigh', 'max', 'ultra'], defaultReasoningEffort: 'low', supportsFast: true },
    { id: 'gpt-6.1-sol', reasoningEfforts: ['low', 'medium', 'high', 'xhigh', 'max', 'ultra'], defaultReasoningEffort: 'low', supportsFast: true },
    { id: 'gpt-5.6-sol', reasoningEfforts: ['none', 'low', 'medium', 'high', 'xhigh', 'max'], defaultReasoningEffort: 'medium', supportsFast: true },
    { id: 'gpt-5.5', reasoningEfforts: ['none', 'low', 'medium', 'high', 'xhigh', 'max'], defaultReasoningEffort: 'medium', supportsFast: true },
    { id: 'gpt-5.4-mini', reasoningEfforts: ['low', 'medium', 'high'], defaultReasoningEffort: 'medium', supportsFast: false },
  ]

  let providers: ProviderProfile[] =
    scenario === 'empty' || scenario === 'onboarding'
      ? []
      : [
          {
            id: 'provider-a',
            name: '主力 OpenAI 中转',
            baseUrl: 'https://relay-gateway-primary-ap-southeast-1.corp-proxy.example.test/openai/v1',
            baseUrls: [
              { id: 'url-a1', name: '亚太主线路', url: 'https://relay-gateway-primary-ap-southeast-1.corp-proxy.example.test/openai/v1' },
              { id: 'url-a2', name: '北美高速线路', url: 'https://us-west.relay.example.test/v1' },
              { id: 'url-a3', name: '欧洲容灾节点', url: 'https://eu-central.relay.example.test/v1' },
              { id: 'url-a4', name: '东京低延迟专线', url: 'https://ap-northeast.relay.example.test/v1' },
            ],
            selectedBaseUrlId: 'url-a1',
            baseUrlStatus: 'managed',
            apiKeys: [
              { id: 'key-a1', name: '主用密钥-A' },
              { id: 'key-a2', name: '备用密钥-B' },
              { id: 'key-a3', name: '压测专用密钥-C' },
            ],
            selectedApiKeyId: 'key-a1',
            apiKeyStatus: 'managed',
            wireApi: 'responses',
            models: ['gpt-6.2-astra', 'gpt-6.1-sol', 'gpt-5.6-sol', 'gpt-5.4-mini'],
            selectedModel: 'gpt-6.2-astra',
            reasoningEfforts: { 'gpt-6.2-astra': 'high', 'gpt-6.1-sol': 'medium', 'gpt-5.6-sol': 'high', 'gpt-5.4-mini': 'medium' },
            fastEnabled: true,
            preferenceConfigured: true,
            apiKeyConfigured: true,
            configurationComplete: true,
            disabledReason: null,
            isActive: true,
            isValid: true,
            validationMessage: null,
          },
          {
            id: 'provider-b',
            name: '备用工作区中转（长名称测试节点）',
            baseUrl: 'https://standby.example.test/v1',
            baseUrls: [
              { id: 'url-b1', name: '默认备用地址', url: 'https://standby.example.test/v1' },
              { id: 'url-b2', name: '专线备用地址', url: 'https://standby-direct.example.test/v1' },
            ],
            selectedBaseUrlId: 'url-b1',
            baseUrlStatus: 'managed',
            apiKeys: [
              { id: 'key-b1', name: '工作区密钥-1' },
              { id: 'key-b2', name: '工作区密钥-2' },
            ],
            selectedApiKeyId: 'key-b1',
            apiKeyStatus: 'managed',
            wireApi: 'responses',
            models: ['gpt-5.4-mini', 'gpt-5.5'],
            selectedModel: 'gpt-5.4-mini',
            reasoningEfforts: { 'gpt-5.4-mini': 'medium', 'gpt-5.5': 'high' },
            fastEnabled: false,
            preferenceConfigured: true,
            apiKeyConfigured: true,
            configurationComplete: true,
            disabledReason: null,
            isActive: false,
            isValid: true,
            validationMessage: null,
          },
          {
            id: 'provider-c',
            name: '实验环境外部配置',
            baseUrl: 'https://external-unmanaged.example.test/v1',
            baseUrls: [],
            selectedBaseUrlId: null,
            baseUrlStatus: 'external',
            apiKeys: [],
            selectedApiKeyId: null,
            apiKeyStatus: 'missing',
            wireApi: 'responses',
            models: ['gpt-5.6-sol'],
            selectedModel: 'gpt-5.6-sol',
            reasoningEfforts: { 'gpt-5.6-sol': 'low' },
            fastEnabled: false,
            preferenceConfigured: true,
            apiKeyConfigured: false,
            configurationComplete: false,
            disabledReason: '缺少命名 API Key，且当前地址尚未保存为命名地址。',
            isActive: false,
            isValid: true,
            validationMessage: null,
          },
        ]

  let connections: ConnectionList = {
    referenceStates: [],
    profiles:
      scenario === 'empty'
        ? []
        : [
            {
              id: 'conn-1',
              name: '主力多节点集群 · 亚太生产线路',
              revision: 4,
              baseUrls: [
                { id: 'url-a1', name: '亚太主线路', url: 'https://relay-gateway-primary-ap-southeast-1.corp-proxy.example.test/openai/v1' },
                { id: 'url-a2', name: '北美高速线路', url: 'https://us-west.relay.example.test/v1' },
                { id: 'url-a3', name: '欧洲容灾节点', url: 'https://eu-central.relay.example.test/v1' },
                { id: 'url-a4', name: '东京低延迟专线', url: 'https://ap-northeast.relay.example.test/v1' },
              ],
              apiKeys: [
                { id: 'key-a1', name: '主用密钥-A' },
                { id: 'key-a2', name: '备用密钥-B' },
                { id: 'key-a3', name: '压测专用密钥-C' },
              ],
            },
            {
              id: 'conn-2',
              name: '备用中转线路 · 欧美高可用通道',
              revision: 2,
              baseUrls: [
                { id: 'url-b1', name: '默认备用地址', url: 'https://standby.example.test/v1' },
                { id: 'url-b2', name: '专线备用地址', url: 'https://standby-direct.example.test/v1' },
              ],
              apiKeys: [
                { id: 'key-b1', name: '工作区密钥-1' },
                { id: 'key-b2', name: '工作区密钥-2' },
              ],
            },
            {
              id: 'conn-3',
              name: '研发内部沙盒网关',
              revision: 1,
              baseUrls: [{ id: 'url-c1', name: '内网网关', url: 'https://sandbox.internal.example.test/v1' }],
              apiKeys: [
                { id: 'key-c1', name: '沙盒默认 Key' },
                { id: 'key-c2', name: '沙盒只读 Key' },
              ],
            },
            {
              id: 'conn-4',
              name: '高速批量评测专用资源池',
              revision: 3,
              baseUrls: [
                { id: 'url-d1', name: '评测入口 A', url: 'https://eval-a.example.test/v1' },
                { id: 'url-d2', name: '评测入口 B', url: 'https://eval-b.example.test/v1' },
              ],
              apiKeys: [
                { id: 'key-d1', name: '评测 Key 01' },
                { id: 'key-d2', name: '评测 Key 02' },
                { id: 'key-d3', name: '评测 Key 03' },
              ],
            },
            {
              id: 'conn-5',
              name: '临时演示与兼容性验证档案',
              revision: 1,
              baseUrls: [{ id: 'url-e1', name: '演示网关', url: 'https://demo.example.test/v1' }],
              apiKeys: [{ id: 'key-e1', name: '演示密钥' }],
            },
            {
              id: 'conn-6',
              name: '长名称测试档案 — 跨区域多密钥故障切换候选资源池 (2026-Q4)',
              revision: 5,
              baseUrls: [
                { id: 'url-f1', name: '华东线路', url: 'https://cn-east.example.test/v1' },
                { id: 'url-f2', name: '华南线路', url: 'https://cn-south.example.test/v1' },
              ],
              apiKeys: [
                { id: 'key-f1', name: '跨区主密钥' },
                { id: 'key-f2', name: '跨区备密钥' },
              ],
            },
          ],
    globalBindings:
      scenario === 'empty'
        ? {}
        : {
            'provider-a': { connectionId: 'conn-1', baseUrlId: 'url-a1', apiKeyId: 'key-a1' },
            'provider-b': { connectionId: 'conn-2', baseUrlId: 'url-b1', apiKeyId: 'key-b1' },
          },
    cliBindings:
      scenario === 'empty'
        ? {}
        : {
            'work-primary-prod': { authMode: 'bearerToken', connectionId: 'conn-1', baseUrlId: 'url-a1', apiKeyId: 'key-a1' },
            'work-batch-long-profile-name-2026': { authMode: 'bearerToken', connectionId: 'conn-1', baseUrlId: 'url-a2', apiKeyId: 'key-a2' },
            'analytics-nightly-runner': { authMode: 'envKey', connectionId: 'conn-1', baseUrlId: 'url-a1', apiKeyId: 'key-a3' },
            'fallback-staging-env': { authMode: 'envKey', connectionId: 'conn-2', baseUrlId: 'url-b1', apiKeyId: 'key-b1' },
            'sandbox-dev-env-with-very-long-identifier-name': { authMode: 'bearerToken', connectionId: 'conn-3', baseUrlId: 'url-c1', apiKeyId: 'key-c1' },
            'regional-east-01': { authMode: 'bearerToken', connectionId: 'conn-6', baseUrlId: 'url-f1', apiKeyId: 'key-f1' },
            'regional-west-02': { authMode: 'bearerToken', connectionId: 'conn-6', baseUrlId: 'url-f2', apiKeyId: 'key-f2' },
            'regional-eu-central-03': { authMode: 'envKey', connectionId: 'conn-6', baseUrlId: 'url-f1', apiKeyId: 'key-f1' },
          },
    modelOptions:
      scenario === 'empty'
        ? []
        : [
            {
              target: { kind: 'connectionKey', connectionId: 'conn-1', baseUrlId: 'url-a1', apiKeyId: 'key-a1' },
              manualModels: ['gpt-6.3-astra'],
              fetchedModels: ['gpt-6.2-sol', 'gpt-6.1-sol', 'gpt-5.6-sol'],
              fetchedAt: '2026-12-12T08:00:00Z',
            },
          ],
    fingerprints: makeFingerprints(),
  }

  let cliProfiles: CliProfileList = {
    codexHome: 'D:\\CodexRelay-Preview\\codex',
    pendingWrite: scenario === 'error',
    groupOrder: [],
    fingerprints: makeFingerprints(),
    profiles:
      scenario === 'empty'
        ? []
        : [
            {
              name: 'work-primary-prod',
              command: 'codex -p work-primary-prod',
              model: 'gpt-6.2-sol',
              modelSource: 'default',
              reasoningEffort: 'high',
              reasoningEffortSource: 'default',
              reasoningEffortOptions: ['low', 'medium', 'high', 'xhigh', 'max', 'ultra'],
              providerId: 'provider-a',
              host: 'relay-gateway-primary-ap-southeast-1.corp-proxy.example.test',
              variable: null,
              inheritsDefault: false,
              problem: null,
              keyStatus: {
                authMode: 'bearerToken',
                presence: 'set',
                matchedKeyName: '主用密钥-A',
                inherited: false,
                shadowedToken: false,
                restriction: 'connectionManaged',
                sharedWith: [],
              },
            },
            {
              name: 'fallback-staging-env',
              command: 'codex -p fallback-staging-env',
              model: 'gpt-5.6-sol',
              modelSource: 'profile',
              reasoningEffort: 'medium',
              reasoningEffortSource: 'profile',
              reasoningEffortOptions: ['none', 'low', 'medium', 'high', 'xhigh', 'max'],
              providerId: 'provider-b',
              host: 'standby.example.test',
              variable: 'RELAY_PROFILE_FALLBACK_STAGING_API_KEY',
              inheritsDefault: false,
              problem: null,
              keyStatus: {
                authMode: 'envKey',
                presence: 'set',
                matchedKeyName: '工作区密钥-1',
                inherited: false,
                shadowedToken: false,
                user: 'set',
                relayProcess: 'notDetected',
                matchedUserKeyName: '工作区密钥-1',
                restriction: 'connectionManaged',
                sharedWith: [],
              },
            },
            {
              name: 'standalone-token-cli',
              command: 'codex -p standalone-token-cli',
              model: null,
              modelSource: 'unset',
              reasoningEffort: null,
              reasoningEffortSource: 'unset',
              reasoningEffortOptions: ['none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'ultra'],
              providerId: 'provider-a',
              host: 'us-west.relay.example.test',
              variable: null,
              inheritsDefault: false,
              problem: null,
              keyStatus: {
                authMode: 'bearerToken',
                presence: 'set',
                matchedKeyName: '备用密钥-B',
                inherited: false,
                shadowedToken: false,
                restriction: null,
                sharedWith: [],
              },
            },
            {
              name: 'legacy-shared-env',
              command: 'codex -p legacy-shared-env',
              model: null,
              modelSource: 'unavailable',
              reasoningEffort: null,
              reasoningEffortSource: 'unavailable',
              reasoningEffortOptions: ['none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'ultra'],
              providerId: 'provider-a',
              host: 'eu-central.relay.example.test',
              variable: 'TEAM_SHARED_OPENAI_KEY',
              inheritsDefault: true,
              problem: null,
              keyStatus: {
                authMode: 'envKey',
                presence: 'notDetected',
                matchedKeyName: null,
                inherited: true,
                shadowedToken: true,
                user: 'notDetected',
                relayProcess: 'notDetected',
                matchedUserKeyName: null,
                restriction: 'sharedVariable',
                sharedWith: ['team-ci-runner'],
              },
            },
          ],
  }

  if (scenario === 'references') {
    connections = { ...connections,
      globalBindings: { ...connections.globalBindings, 'preview-missing-global': { connectionId: 'conn-1', baseUrlId: 'url-a1', apiKeyId: 'key-a1' } },
      cliBindings: { ...connections.cliBindings, 'work-primary-prod': { ...connections.cliBindings['work-primary-prod']!, authMode: 'envKey' } },
    }
  }
  const repairedReferences = new Set<string>()
  const repairSessions = new Map<string, { scope: 'global' | 'cli'; target: string }>()
  function connectionSnapshot(): ConnectionList {
    return {
      ...connections, fingerprints: makeFingerprints(),
      referenceStates: (['global', 'cli'] as const).flatMap(scope => Object.entries(scope === 'global' ? connections.globalBindings : connections.cliBindings).map(([target, binding]) => {
        const actual = scope === 'global' ? providers.find(item => item.id === target) : cliProfiles.profiles.find(item => item.name === target)
        const changed = scenario === 'references' && scope === 'cli' && target === 'work-primary-prod' && !repairedReferences.has(`${scope}:${target}`)
        return { scope, target, connectionId: binding.connectionId, targetName: scope === 'global' && actual && 'name' in actual ? actual.name : null,
          status: !actual ? 'missingTarget' as const : changed ? 'modified' as const : 'matched' as const,
          reasons: !actual ? ['targetMissing'] : changed ? ['authModeChanged', 'fileChanged'] : [],
          actualAuthMode: scope === 'cli' && actual && 'keyStatus' in actual ? actual.keyStatus?.authMode ?? null : null,
          observation: !actual ? 'missing' : `preview-${revision}`,
        }
      })),
    }
  }

  const healthReport: HealthReport = {
    level: scenario === 'error' ? 'error' : 'warning',
    configDirectory: 'D:\\CodexRelay-Preview\\codex',
    currentProvider: scenario === 'empty' || scenario === 'onboarding' ? null : 'provider-a',
    generatedAt: '2026-12-09T09:35:00Z',
    checks:
      scenario === 'error'
        ? [
            {
              id: 'config-parse',
              label: 'Codex 配置',
              level: 'error',
              message: '无法解析 config.toml。软件没有修改该文件，请查看自检详情或从备份恢复。',
              details: ['检测文件：config.toml', '错误码：INVALID_CONFIG_TOML', '错误位置：第 18 行附近存在 TOML 语法错误'],
              suggestion: '请在修复 config.toml 语法错误后重新自检，或前往备份恢复还原最近备份。',
              actions: [
                { kind: 'open-backups', label: '前往备份恢复' },
                { kind: 'open-config-directory', label: '打开配置目录' },
              ],
            },
            { id: 'active-provider', label: '当前 Provider', level: 'normal', message: '主力 OpenAI 中转 配置完整并已启用。' },
            {
              id: 'auth-key-match',
              label: 'API Key 一致性',
              level: 'error',
              message: '当前认证密钥与已保存命名密钥不一致。',
              details: ['当前 Provider：provider-a', '状态：auth.json 当前认证密钥与该 Provider 已保存命名密钥不匹配'],
              suggestion: '请前往全局配置导入当前密钥，或重新应用目标命名密钥。',
              actions: [{ kind: 'open-global-config', label: '前往全局配置' }],
            },
            {
              id: 'codex-cli',
              label: 'Codex CLI',
              level: 'warning',
              message: '未检测到 Codex CLI，但 Provider 配置管理功能仍可使用。',
              details: ['探测结果：未在当前系统 PATH 中找到 codex 可执行文件'],
              suggestion: '如需使用 Codex CLI 或兼容性测试，请安装 Codex CLI 并确认已加入 PATH；仅管理配置可忽略此警告。',
            },
            { id: 'backups', label: '事务备份', level: 'normal', message: '最近备份可用，共保留 2 份。' },
            { id: 'autostart', label: '开机启动', level: 'normal', message: 'Windows 当前用户级状态一致。' },
          ]
        : [
            { id: 'config-file', label: 'Codex 配置文件', level: 'normal', message: 'config.toml 格式正确，可安全读取。' },
            { id: 'active-provider', label: '当前 Provider', level: 'normal', message: '主力 OpenAI 中转 配置完整并已启用。' },
            { id: 'api-key-consistency', label: 'API Key 一致性', level: 'normal', message: '当前认证与 Provider 选择一致。' },
            {
              id: 'external-modification',
              label: '外部修改',
              level: 'warning',
              message: '检测到 1 个受管配置文件在基线后发生了变化。',
              details: ['config.toml：内容已变更'],
              suggestion: '请确认上述变更是否由你本人或其他工具引起；核对无误后点击「确认并更新基线」即可消除警告，若非预期可从备份恢复。',
              actions: [
                { kind: 'acknowledge-external-modification', label: '确认并更新基线' },
                { kind: 'open-config-directory', label: '打开配置目录' },
                { kind: 'open-backups', label: '前往备份恢复' },
              ],
            },
            {
              id: 'codex-cli',
              label: 'Codex CLI',
              level: 'warning',
              message: '未检测到 Codex CLI，但 Provider 配置管理功能仍可使用。',
              details: ['探测结果：未在当前系统 PATH 中找到 codex 可执行文件'],
              suggestion: '如需使用 Codex CLI 或兼容性测试，请安装 Codex CLI 并确认已加入 PATH；仅管理配置可忽略此警告。',
            },
            { id: 'backups', label: '事务备份', level: 'normal', message: '最近备份可用，共保留 2 份。' },
            { id: 'autostart', label: '开机启动', level: 'normal', message: 'Windows 当前用户级状态一致。' },
          ],
  }

  const backups: BackupInventory =
    scenario === 'empty'
      ? { backups: [], unavailableBackups: [] }
      : {
          backups: [
            {
              directoryName: '20261209-093000-tx-001',
              metadata: {
                schemaVersion: 2,
                transactionId: 'tx-20261209-093000-a1b2',
                createdAt: '2026-12-09T09:30:00Z',
                operation: 'switch_provider',
                providerId: 'provider-a',
                configExisted: true,
                authExisted: true,
                providersExisted: true,
                preferencesExisted: true,
                profilesExisted: true,
                appVersion: '0.7.0',
              },
              files: ['config.toml', 'auth.json', 'providers.json', 'provider-preferences.json', 'profiles.json', 'metadata.json'],
              compatibility: 'current',
            },
            {
              directoryName: '20261208-181200-tx-002',
              metadata: {
                schemaVersion: 1,
                transactionId: 'tx-20261208-181200-c3d4',
                createdAt: '2026-12-08T18:12:00Z',
                operation: 'update_provider',
                providerId: 'provider-b',
                configExisted: true,
                authExisted: true,
                providersExisted: true,
                preferencesExisted: false,
                appVersion: '0.4.0',
              },
              files: ['config.toml', 'auth.json', 'providers.json', 'metadata.json'],
              compatibility: 'legacyWithoutPreferences',
            },
          ],
          unavailableBackups: [
            {
              directoryName: '20261201-corrupted-snapshot-very-long-folder-name',
              code: 'BACKUP_METADATA_INVALID',
              message: 'metadata.json 损坏，无法验证备份完整性。',
              canOpenMetadata: true,
            },
          ],
        }

  let settingsState: SettingsState = {
    settings: {
      autostartEnabled: true,
      trayOnlyOnAutostart: true,
      closeToTray: true,
      showWindowOnManualStart: true,
      window: { width: 900, height: 620, x: 100, y: 100 },
      firstRunCompleted: scenario !== 'onboarding',
      networkProxy: { enabled: true, url: 'http://127.0.0.1:7890' },
    },
    autostart: { configuredEnabled: true, actualEnabled: true, isConsistent: true },
  }

  let callbackSeq = 1
  const ok = <T,>(data: T) => ({ success: true, data, error: null })

  const previewWindow = window as PreviewWindow
  previewWindow.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener() {},
  }

  previewWindow.__TAURI_INTERNALS__ = {
    transformCallback() {
      return callbackSeq++
    },
    unregisterCallback() {},
    async invoke(cmd: string, args?: Record<string, unknown>) {
      if (cmd === 'plugin:event|listen') return callbackSeq++
      if (cmd === 'plugin:event|unlisten') return null
      if (cmd === 'plugin:app|version') return '0.7.0'
      if (cmd === 'plugin:updater|check') {
        if (scenario === 'error') {
          return {
            rid: 1,
            currentVersion: '0.7.0',
            version: '0.8.0',
            date: '2026-12-09T08:00:00Z',
            body: '## 新版本特性\n- 全面升级 Windows 桌面端信息架构与视觉体验\n- 优化连接档案多列网格与 CLI Profile 批量创建体验',
          }
        }
        return null
      }

      switch (cmd) {
        case 'list_providers':
          return ok({
            providers,
            activeProviderId: providers.find((item) => item.isActive)?.id ?? null,
            currentAuthImportAvailable: scenario === 'error',
            fingerprints: makeFingerprints(),
            modelCatalog,
          })
        case 'switch_provider': {
          const targetId = String(args?.providerId ?? '')
          providers = providers.map((item) => ({ ...item, isActive: item.id === targetId }))
          revision += 1
          const active = providers.find((item) => item.isActive)
          return ok({
            providers,
            activeProviderId: targetId,
            message: `已切换到「${active?.name ?? targetId}」。请重启 Codex 后生效。`,
          })
        }
        case 'select_provider_base_url': {
          const input = args?.input as { providerId: string; baseUrlId: string }
          providers = providers.map((item) => {
            if (item.id !== input.providerId) return item
            const found = item.baseUrls.find((entry) => entry.id === input.baseUrlId)
            return found ? { ...item, selectedBaseUrlId: found.id, baseUrl: found.url } : item
          })
          revision += 1
          return ok({ providers, message: '已切换 Base URL；若为当前生效配置，请重启 Codex 后生效。' })
        }
        case 'select_provider_api_key': {
          const input = args?.input as { providerId: string; apiKeyId: string }
          providers = providers.map((item) =>
            item.id === input.providerId ? { ...item, selectedApiKeyId: input.apiKeyId } : item,
          )
          revision += 1
          return ok({ providers, message: '已切换 API Key；若为当前生效配置，请重启 Codex 后生效。' })
        }
        case 'update_provider_preference': {
          const input = args?.input as { providerId: string; model: string; reasoningEffort: string }
          providers = providers.map((item) => {
            if (item.id !== input.providerId) return item
            const catalogEntry = modelCatalog.find((entry) => entry.id === input.model)
            return {
              ...item,
              selectedModel: input.model,
              reasoningEfforts: { ...item.reasoningEfforts, [input.model]: input.reasoningEffort },
              fastEnabled: catalogEntry?.supportsFast ? item.fastEnabled : false,
            }
          })
          revision += 1
          return ok({ providers, message: '模型与推理强度偏好已保存。' })
        }
        case 'update_provider_fast': {
          const input = args?.input as { providerId: string; enabled: boolean }
          providers = providers.map((item) =>
            item.id === input.providerId ? { ...item, fastEnabled: input.enabled } : item,
          )
          revision += 1
          return ok({ providers, message: input.enabled ? '已开启 Fast 服务层。' : '已关闭 Fast 服务层。' })
        }
        case 'list_connection_profiles':
          return ok(connectionSnapshot())
        case 'prepare_connection_reference_repair': {
          const input = args?.input as { scope: 'global' | 'cli'; target: string }
          const reference = connectionSnapshot().referenceStates.find(row => row.scope === input.scope && row.target === input.target)
          if (!reference) return { success: false, error: { code: 'EXTERNAL_MODIFICATION_CONFLICT', message: '关联已变化，请重新核对。' } }
          const repairToken = `preview-repair-${callbackSeq++}`
          repairSessions.set(repairToken, input)
          return ok({ repairToken, reference, canClear: reference.status === 'missingTarget', canRebind: reference.status !== 'missingTarget' })
        }
        case 'clear_missing_connection_reference': {
          const session = repairSessions.get(String(args?.repairToken))
          if (!session) return { success: false, error: { code: 'CONNECTION_REPAIR_EXPIRED', message: '处理会话已失效。' } }
          repairSessions.delete(String(args?.repairToken))
          const bindings = { ...(session.scope === 'global' ? connections.globalBindings : connections.cliBindings) }
          delete bindings[session.target]
          connections = { ...connections, ...(session.scope === 'global' ? { globalBindings: bindings } : { cliBindings: bindings }) }
          revision++
          return ok(connectionSnapshot())
        }
        case 'rebind_connection_reference': {
          const input = args?.input as { repairToken: string; connectionId: string; baseUrlId: string; apiKeyId: string; authMode: 'envKey' | 'bearerToken' | null }
          const session = repairSessions.get(input.repairToken)
          if (!session) return { success: false, error: { code: 'CONNECTION_REPAIR_EXPIRED', message: '处理会话已失效。' } }
          repairSessions.delete(input.repairToken)
          const binding = { connectionId: input.connectionId, baseUrlId: input.baseUrlId, apiKeyId: input.apiKeyId, ...(input.authMode ? { authMode: input.authMode } : {}) }
          connections = { ...connections, ...(session.scope === 'global' ? { globalBindings: { ...connections.globalBindings, [session.target]: binding } } : { cliBindings: { ...connections.cliBindings, [session.target]: binding } }) }
          repairedReferences.add(`${session.scope}:${session.target}`)
          revision++
          return ok(connectionSnapshot())
        }
        case 'create_cli_profiles': {
          const input = args?.input as {
            connectionId: string
            baseUrlId: string
            entries: Array<{ profileName: string; apiKeyId: string; authMode?: 'bearerToken' | 'envKey'; model?: string }>
          }
          const profile = connections.profiles.find((item) => item.id === input.connectionId)
          const url = profile?.baseUrls.find((item) => item.id === input.baseUrlId)
          const host = url ? new URL(url.url).host : 'example.test'
          const nextBindings = { ...connections.cliBindings }
          let nextList = [...cliProfiles.profiles]
          for (const entry of input.entries) {
            const authMode = entry.authMode ?? 'bearerToken'
            const keyName = profile?.apiKeys.find((item) => item.id === entry.apiKeyId)?.name ?? null
            nextBindings[entry.profileName] = {
              authMode,
              connectionId: input.connectionId,
              baseUrlId: input.baseUrlId,
              apiKeyId: entry.apiKeyId,
            }
            const generated = {
              name: entry.profileName,
              command: entry.profileName.startsWith('-') ? `codex --profile=${entry.profileName}` : `codex -p ${entry.profileName}`,
              model: entry.model ?? null,
              modelSource: entry.model ? 'profile' as const : 'unset' as const,
              reasoningEffort: null,
              reasoningEffortSource: 'unset' as const,
              reasoningEffortOptions:
                modelCatalog.find((item) => item.id === entry.model)?.reasoningEfforts
                ?? ['none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'ultra'],
              providerId: `relay-${entry.profileName}`,
              host,
              variable: authMode === 'envKey' ? `RELAY_PROFILE_${entry.profileName.toUpperCase()}_API_KEY` : null,
              inheritsDefault: false,
              problem: null,
              keyStatus: authMode === 'envKey'
                ? {
                    authMode: 'envKey' as const,
                    presence: 'set' as const,
                    matchedKeyName: keyName,
                    inherited: false,
                    shadowedToken: false,
                    user: 'set' as const,
                    relayProcess: 'unavailable' as const,
                    matchedUserKeyName: keyName,
                    restriction: 'connectionManaged' as const,
                    sharedWith: [],
                  }
                : {
                    authMode: 'bearerToken' as const,
                    presence: 'set' as const,
                    matchedKeyName: keyName,
                    inherited: false,
                    shadowedToken: false,
                    restriction: 'connectionManaged' as const,
                    sharedWith: [],
                  },
            }
            nextList = [...nextList.filter((item) => item.name !== entry.profileName), generated]
          }
          revision += 1
          connections = { ...connections, cliBindings: nextBindings, fingerprints: makeFingerprints() }
          cliProfiles = { ...cliProfiles, profiles: nextList }
          return ok(connections)
        }
        case 'update_cli_profile_model_options': {
          const input = args?.input as { profileName: string; modelId: string; action: 'add' | 'remove' }
          const binding = connections.cliBindings[input.profileName]
          const target = binding
            ? { kind: 'connectionKey' as const, connectionId: binding.connectionId, baseUrlId: binding.baseUrlId, apiKeyId: binding.apiKeyId }
            : { kind: 'profile' as const, profileName: input.profileName }
          const current = connections.modelOptions.find((item) => JSON.stringify(item.target) === JSON.stringify(target))
          const manualModels = current?.manualModels ? [...current.manualModels] : []
          if (input.action === 'add' && !manualModels.includes(input.modelId)) manualModels.push(input.modelId)
          if (input.action === 'remove') {
            const index = manualModels.indexOf(input.modelId)
            if (index >= 0) manualModels.splice(index, 1)
          }
          const rest = connections.modelOptions.filter((item) => JSON.stringify(item.target) !== JSON.stringify(target))
          if (manualModels.length || current?.fetchedModels.length) {
            rest.push({ target, manualModels, fetchedModels: current?.fetchedModels ?? [], fetchedAt: current?.fetchedAt ?? null })
          }
          connections = { ...connections, modelOptions: rest, fingerprints: makeFingerprints() }
          revision += 1
          return ok(connections)
        }
        case 'fetch_cli_profile_models': {
          const input = args?.input as { profileName: string }
          const binding = connections.cliBindings[input.profileName]
          if (!binding) return { success: false, data: null, error: { code: 'PROFILE_CONNECTION_REQUIRED', message: '请先为此 Profile 关联连接档案，再获取模型列表。' } }
          const target = { kind: 'connectionKey' as const, connectionId: binding.connectionId, baseUrlId: binding.baseUrlId, apiKeyId: binding.apiKeyId }
          const current = connections.modelOptions.find((item) => JSON.stringify(item.target) === JSON.stringify(target))
          const rest = connections.modelOptions.filter((item) => JSON.stringify(item.target) !== JSON.stringify(target))
          rest.push({ target, manualModels: current?.manualModels ?? [], fetchedModels: ['gpt-6.2-sol', 'gpt-5.6-sol'], fetchedAt: new Date().toISOString() })
          connections = { ...connections, modelOptions: rest, fingerprints: makeFingerprints() }
          revision += 1
          return ok(connections)
        }
        case 'apply_cli_profile_model': {
          const input = args?.input as { profileName: string; modelId: string }
          const nextOptions =
            modelCatalog.find((entry) => entry.id === input.modelId)?.reasoningEfforts
            ?? ['none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'ultra']
          cliProfiles = {
            ...cliProfiles,
            profiles: cliProfiles.profiles.map((item) =>
              item.name === input.profileName
                ? { ...item, model: input.modelId, modelSource: 'profile' as const, reasoningEffortOptions: nextOptions }
                : item,
            ),
          }
          revision += 1
          return ok(connectionSnapshot())
        }
        case 'apply_cli_profile_reasoning_effort': {
          const input = args?.input as { profileName: string; reasoningEffort: string | null }
          cliProfiles = {
            ...cliProfiles,
            profiles: cliProfiles.profiles.map((item) =>
              item.name === input.profileName
                ? {
                    ...item,
                    reasoningEffort: input.reasoningEffort,
                    reasoningEffortSource: input.reasoningEffort ? ('profile' as const) : ('unset' as const),
                  }
                : item,
            ),
          }
          revision += 1
          return ok(connectionSnapshot())
        }
        case 'open_cli_profile_file':
          return ok(undefined)
        case 'delete_cli_profile': {
          const targetName = String(args?.profileName ?? '')
          const nextBindings = { ...connections.cliBindings }
          delete nextBindings[targetName]
          revision += 1
          connections = { ...connections, cliBindings: nextBindings, fingerprints: makeFingerprints() }
          cliProfiles = { ...cliProfiles, profiles: cliProfiles.profiles.filter((item) => item.name !== targetName) }
          return ok(connections)
        }
        case 'list_cli_profiles':
          return ok(cliProfiles)
        case 'reorder_cli_profiles': {
          const input = args?.input as { profileNames?: string[]; groupOrder?: string[] } | undefined
          revision += 1
          const nextFingerprints = makeFingerprints()
          let nextProfiles = cliProfiles.profiles
          if (input?.profileNames?.length) {
            const byName = new Map(cliProfiles.profiles.map((item) => [item.name, item]))
            const ordered = input.profileNames
              .map((name) => byName.get(name))
              .filter((item): item is (typeof cliProfiles.profiles)[number] => Boolean(item))
            const seen = new Set(ordered.map((item) => item.name))
            nextProfiles = [
              ...ordered,
              ...cliProfiles.profiles.filter((item) => !seen.has(item.name)),
            ]
          }
          cliProfiles = {
            ...cliProfiles,
            profiles: nextProfiles,
            groupOrder: input?.groupOrder ? [...input.groupOrder] : (cliProfiles.groupOrder ?? []),
            fingerprints: nextFingerprints,
          }
          connections = { ...connections, fingerprints: nextFingerprints }
          return ok(cliProfiles)
        }

        case 'get_settings':
          return ok(settingsState)
        case 'save_settings': {
          const next = args?.settings as SettingsState['settings']
          settingsState = { ...settingsState, settings: { ...next } }
          return ok(settingsState)
        }
        case 'set_autostart': {
          const enabled = Boolean(args?.enabled)
          settingsState = {
            settings: { ...settingsState.settings, autostartEnabled: enabled },
            autostart: { configuredEnabled: enabled, actualEnabled: enabled, isConsistent: true },
          }
          return ok(settingsState)
        }
        case 'run_critical_self_check':
        case 'run_extended_self_check':
          return ok(healthReport)
        case 'acknowledge_self_check_baseline': {
          healthReport.checks = healthReport.checks.map((item) =>
            item.id === 'external-modification'
              ? {
                  id: item.id,
                  label: item.label,
                  level: 'normal',
                  message: '关键自检后配置文件未发生外部变化。',
                }
              : item,
          )
          healthReport.level = healthReport.checks.some((item) => item.level === 'error')
            ? 'error'
            : healthReport.checks.some((item) => item.level === 'warning')
              ? 'warning'
              : 'normal'
          return ok(healthReport)
        }
        case 'list_backups':
          return ok(backups)
        case 'get_provider_api_keys_for_management':
        case 'get_connection_keys_for_management':
          return ok({
            providerId: String(args?.providerId ?? args?.connectionId ?? 'provider-a'),
            entries: [
              { id: 'key-a1', name: '主用密钥-A', apiKey: 'test-key-main-a1-not-real' },
              { id: 'key-a2', name: '备用密钥-B', apiKey: 'test-key-backup-a2-not-real' },
              { id: 'key-a3', name: '压测专用密钥-C', apiKey: 'test-key-ci-a3-not-real' },
            ],
            selectedApiKeyId: 'key-a1',
            apiKeyStatus: 'managed',
            fingerprints: makeFingerprints(),
          })
        case 'test_provider_api':
          return ok({
            providerId: String(args?.providerId ?? 'provider-a'),
            kind: 'api',
            status: 'passed',
            code: 'OK',
            message: 'API 可用性测试通过。',
            model: 'gpt-6.2-astra',
            durationMs: 245,
            testedAt: new Date().toISOString(),
            httpStatus: 200,
            codexVersion: null,
            trace: {
              request: {
                method: 'POST',
                url: 'https://relay-gateway-primary-ap-southeast-1.corp-proxy.example.test/openai/v1/responses',
                body: JSON.stringify({ model: 'gpt-6.2-astra', stream: false, max_output_tokens: 16 }, null, 2),
              },
              response: {
                status: 200,
                body: JSON.stringify({ id: 'resp_preview_01', status: 'completed', output_text: 'ok' }, null, 2),
                bodyTruncated: false,
              },
            },
          })
        default:
          return ok(null)
      }
    },
  }
}
