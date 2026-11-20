import { describe, expect, it } from 'vitest'
import { bannerMessage } from './environment'
import type { EnvironmentStatus, ToolStatus } from './types'

const ok = (required: string, version: string): ToolStatus => ({
  state: 'ok',
  path: '/bin/x',
  version,
  required,
  message: 'Listo',
})
const missing = (required: string): ToolStatus => ({
  state: 'missing',
  path: null,
  version: null,
  required,
  message: 'No se encontró',
})

describe('bannerMessage', () => {
  it('banner_is_null_when_ready', () => {
    const s: EnvironmentStatus = { java: ok('17', '21'), node: ok('22.18', '24.1.0') }
    expect(bannerMessage(s)).toBeNull()
  })

  it('banner_names_both_languages_when_both_missing', () => {
    const text = bannerMessage({ java: missing('17'), node: missing('22.18') }) ?? ''
    expect(text).toContain('Java')
    expect(text).toContain('TypeScript')
    expect(text).toContain('JDK')
    expect(text).toContain('Node.js')
  })

  it('banner_mentions_old_node_version', () => {
    const text =
      bannerMessage({
        java: ok('17', '21'),
        node: { ...ok('22.18', '20.11.0'), state: 'outdated' },
      }) ?? ''
    expect(text).toContain('20.11.0')
    expect(text).toContain('22.18')
    expect(text).toContain('TypeScript')
    expect(text).not.toContain('Java')
  })
})
