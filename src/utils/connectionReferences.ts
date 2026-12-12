import type { ConnectionReferenceStatus } from '../types/connection'

export const referenceStatusLabels: Record<ConnectionReferenceStatus, string> = {
  matched: '正常关联',
  missingTarget: '目标已不存在',
  modified: '配置已变化',
  unavailable: '暂无法核验',
}

const reasonLabels: Record<string, string> = {
  targetMissing: '目标配置已不存在，旧关联记录仍保留。',
  targetUnreadable: '目标文件无法安全读取，请核对文件状态。',
  invalidConfiguration: '目标配置无法解析或缺少必要字段。',
  unsupportedConfiguration: '目标配置包含不支持的选项。',
  urlChanged: '当前地址与关联记录不同。',
  authModeChanged: '实际认证方式与关联记录不同。',
  credentialChanged: '当前凭据与档案选中的 Key 不匹配。',
  credentialUnavailable: '当前凭据暂无法核验。',
  variableChanged: '当前环境变量与关联记录不同。',
  variableOwnershipChanged: '环境变量已被共享或不再属于当前入口。',
  fileChanged: 'Profile 文件与上次关联时不同。',
  sourceUnavailable: '关联的档案、地址或 Key 不可用。',
  targetChangedDuringRead: '读取期间配置发生变化，请刷新后重试。',
}

export function referenceReason(reason: string): string {
  return reasonLabels[reason] ?? '关联状态需要重新核对。'
}
