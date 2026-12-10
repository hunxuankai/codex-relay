export const PROFILE_NAME_PATTERN = /^[A-Za-z0-9_-]{1,240}$/
export const MODEL_ID_PATTERN = /^[A-Za-z0-9_./:][A-Za-z0-9_./:-]{0,239}$/

export function formatProfileCommand(name: string): string {
  const trimmed = name.trim()
  if (!trimmed) return 'codex -p <name>'
  return trimmed.startsWith('-') ? `codex --profile=${trimmed}` : `codex -p ${trimmed}`
}

export function slugifyProfileSegment(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .replace(/-{2,}/g, '-')
    .slice(0, 40)
}

export function suggestCliProfileName(
  connectionName: string,
  connectionId: string,
  keyName: string,
  index: number,
  usedLower: Set<string>,
): string {
  const prefix = slugifyProfileSegment(connectionName) || slugifyProfileSegment(connectionId) || 'profile'
  const suffix = slugifyProfileSegment(keyName) || `k${index + 1}`
  const base = `${prefix}-${suffix}`.slice(0, 220)
  let candidate = base
  let counter = 2
  while (usedLower.has(candidate.toLowerCase())) {
    candidate = `${base}-${counter}`.slice(0, 240)
    counter += 1
  }
  usedLower.add(candidate.toLowerCase())
  return candidate
}
