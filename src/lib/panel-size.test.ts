import { describe, expect, it } from 'vitest'
import { PANEL, STATEMENT, clampSize, loadSize, saveSize } from './panel-size'

const memory = (initial: Record<string, string> = {}) => {
  const data = { ...initial }
  return {
    getItem: (k: string) => data[k] ?? null,
    setItem: (k: string, v: string) => {
      data[k] = v
    },
    data,
  }
}

describe('clampSize', () => {
  it('keeps_a_size_that_fits', () => {
    expect(clampSize(PANEL, 300, 800)).toBe(300)
  })

  it('never_below_the_minimum', () => {
    expect(clampSize(PANEL, 20, 800)).toBe(PANEL.min)
  })

  it('leaves_room_for_the_editor', () => {
    // The editor keeps at least 160 px of the 600 available.
    expect(clampSize(PANEL, 590, 600)).toBe(440)
    // And 360 px of the width next to the statement.
    expect(clampSize(STATEMENT, 900, 1000)).toBe(640)
  })

  it('minimum_wins_in_a_tiny_window', () => {
    expect(clampSize(PANEL, 300, 200)).toBe(PANEL.min)
  })

  it('rounds_to_whole_pixels', () => {
    expect(clampSize(PANEL, 250.6, 800)).toBe(251)
  })
})

describe('size storage', () => {
  it('defaults_when_nothing_is_stored', () => {
    expect(loadSize(PANEL, memory())).toBe(PANEL.fallback)
    expect(loadSize(STATEMENT, memory())).toBe(STATEMENT.fallback)
  })

  it('round_trips', () => {
    const store = memory()
    saveSize(PANEL, store, 340)
    saveSize(STATEMENT, store, 520)
    expect(loadSize(PANEL, store)).toBe(340)
    expect(loadSize(STATEMENT, store)).toBe(520)
  })

  it('defaults_on_garbage', () => {
    expect(loadSize(PANEL, memory({ [PANEL.key]: 'abc' }))).toBe(PANEL.fallback)
    expect(loadSize(PANEL, memory({ [PANEL.key]: '-5' }))).toBe(PANEL.fallback)
  })

  it('survives_unavailable_storage', () => {
    const broken = {
      getItem: () => {
        throw new Error('blocked')
      },
      setItem: () => {
        throw new Error('blocked')
      },
    }
    expect(loadSize(PANEL, broken)).toBe(PANEL.fallback)
    expect(() => saveSize(PANEL, broken, 300)).not.toThrow()
  })
})
