import { describe, expect, it } from 'vitest'
import { PANEL_DEFAULT, PANEL_MIN, clampPanelHeight, loadPanelHeight, savePanelHeight } from './panel-size'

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

describe('clampPanelHeight', () => {
  it('keeps_a_height_that_fits', () => {
    expect(clampPanelHeight(300, 800)).toBe(300)
  })

  it('never_below_the_minimum', () => {
    expect(clampPanelHeight(20, 800)).toBe(PANEL_MIN)
  })

  it('leaves_room_for_the_editor', () => {
    // The editor keeps at least 160 px of the 600 available.
    expect(clampPanelHeight(590, 600)).toBe(440)
  })

  it('minimum_wins_in_a_tiny_window', () => {
    expect(clampPanelHeight(300, 200)).toBe(PANEL_MIN)
  })

  it('rounds_to_whole_pixels', () => {
    expect(clampPanelHeight(250.6, 800)).toBe(251)
  })
})

describe('panel height storage', () => {
  it('defaults_when_nothing_is_stored', () => {
    expect(loadPanelHeight(memory())).toBe(PANEL_DEFAULT)
  })

  it('round_trips', () => {
    const store = memory()
    savePanelHeight(store, 340)
    expect(loadPanelHeight(store)).toBe(340)
  })

  it('defaults_on_garbage', () => {
    expect(loadPanelHeight(memory({ 'codearena.panelHeight': 'abc' }))).toBe(PANEL_DEFAULT)
    expect(loadPanelHeight(memory({ 'codearena.panelHeight': '-5' }))).toBe(PANEL_DEFAULT)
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
    expect(loadPanelHeight(broken)).toBe(PANEL_DEFAULT)
    expect(() => savePanelHeight(broken, 300)).not.toThrow()
  })
})
