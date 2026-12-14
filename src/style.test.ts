import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const styles = readFileSync('src/style.css', 'utf8')
const app = readFileSync('src/App.vue', 'utf8')
const notificationCenter = readFileSync('src/components/AppNotificationCenter.vue', 'utf8')
const confirmDialog = readFileSync('src/components/ConfirmDialog.vue', 'utf8')
const providerList = readFileSync('src/components/ProviderList.vue', 'utf8')
const selfCheckErrorBanner = readFileSync('src/components/SelfCheckErrorBanner.vue', 'utf8')

function collectVueSources(directory: string): Array<{ path: string; source: string }> {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name)
    if (entry.isDirectory()) return collectVueSources(path)
    if (!entry.isFile() || !entry.name.endsWith('.vue')) return []
    return [{ path: path.replace(/\\/g, '/'), source: readFileSync(path, 'utf8') }]
  })
}

function escapeRegExp(value: string) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

function findDirectButtonColorOverrides() {
  return collectVueSources('src').flatMap(({ path, source }) => {
    const buttonClasses = new Set<string>()
    for (const button of source.matchAll(/<ElButton\b([\s\S]*?)>/g)) {
      const classAttribute = (button[1] ?? '').match(/\bclass="([^"]+)"/)
      for (const className of (classAttribute?.[1] ?? '').split(/\s+/)) {
        if (className) buttonClasses.add(className)
      }
    }

    const styles = [...source.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>/g)]
      .map((match) => match[1] ?? '')
      .join('\n')

    return [...buttonClasses].flatMap((className) => {
      const rule = new RegExp(`\\.${escapeRegExp(className)}\\s*\\{([\\s\\S]*?)\\}`, 'g')
      return [...styles.matchAll(rule)]
        .filter((match) =>
          /(?:^|[;\n])\s*(?:color|background(?:-color)?|border-color)\s*:/.test(match[1] ?? ''),
        )
        .map(() => `${path}: .${className}`)
    })
  })
}

describe('global Windows visual system', () => {
  it('uses reusable color tokens for light and dark themes', () => {
    expect(styles).toContain('--surface:')
    expect(styles).toContain('--text-primary:')
    expect(styles).toContain('--el-color-primary: var(--accent)')
    expect(styles).toContain('--el-bg-color: var(--surface)')
    expect(styles).toContain('@media (prefers-color-scheme: dark)')
  })

  it('separates danger text from the high-contrast danger button background', () => {
    expect(styles).toContain('--danger-button-background:')
    expect(styles).toContain('--on-danger:')
    expect(confirmDialog).toContain("props.tone === 'danger' ? 'danger' : 'primary'")
  })

  it('uses the compact desktop density while keeping keyboard focus visible', () => {
    expect(app).toContain('<ElConfigProvider :locale="zhCn" size="default"')
    expect(styles).toMatch(/\.el-button[\s\S]*min-height:\s*36px/)
    expect(styles).toMatch(/\.el-input__wrapper[\s\S]*min-height:\s*36px/)
    expect(styles).not.toContain('min-height: 44px')
    expect(styles).toContain(':focus-visible')
  })

  it('does not override Element Plus internal buttons and inputs with legacy element selectors', () => {
    expect(styles).not.toMatch(/\nbutton\s*\{/)
    expect(styles).not.toContain('button:hover:not(:disabled)')
    expect(styles).not.toContain("input:not([type='checkbox'])")
    expect(styles).not.toContain("input[type='checkbox']")
  })

  it('keeps disabled semantic buttons readable instead of using white text on pale fills', () => {
    expect(styles).toContain('.el-button--primary.is-disabled')
    expect(styles).toContain('--el-button-disabled-text-color: var(--accent-strong)')
    expect(styles).toContain('.el-button--danger.is-disabled')
    expect(styles).toContain('--el-button-disabled-text-color: var(--danger)')
  })

  it('lets Element Plus own semantic state colors across decorated buttons', () => {
    expect(findDirectButtonColorOverrides()).toEqual([])
  })

  it('provides a narrow-window layout without a fixed desktop width', () => {
    expect(styles).toMatch(/@media \(max-width:\s*\d+px\)/)
    expect(styles).not.toMatch(/\.app-shell[\s\S]*width:\s*9\d\dpx/)
  })

  it('keeps the self-check error banner prominent across themes and narrow windows', () => {
    expect(selfCheckErrorBanner).toContain('color: var(--danger)')
    expect(selfCheckErrorBanner).toContain('background: var(--danger-soft)')
    expect(selfCheckErrorBanner).toMatch(/@media \(max-width:\s*\d+px\)/)
  })

  it('renders operation notifications in a fixed bottom-right stack above the status bar without in-flow banner slots', () => {
    expect(app).not.toContain('.app-notification-slot')
    expect(notificationCenter).toMatch(/\.app-notification-center\s*\{[\s\S]*?position:\s*fixed/)
    expect(notificationCenter).toMatch(/\.app-notification-center\s*\{[\s\S]*?right:\s*1rem/)
    expect(notificationCenter).toMatch(/\.app-notification-center\s*\{[\s\S]*?pointer-events:\s*none/)
    expect(notificationCenter).toMatch(/\.app-notification-center--with-status-bar\s*\{[\s\S]*?bottom:\s*3\.1rem/)
    expect(notificationCenter).toMatch(/\.notification-card\s*\{[\s\S]*?pointer-events:\s*auto/)
    expect(notificationCenter).toMatch(/\.notification-card\s*\{[\s\S]*?background:\s*var\(--surface-elevated\)/)
    expect(notificationCenter).toMatch(/@media \(max-width:\s*640px\)/)
  })

  it('keeps Provider list tracks packed at the top of its pane', () => {
    expect(providerList).toMatch(/\.provider-list\s*{[^}]*align-content:\s*start/)
  })
})
