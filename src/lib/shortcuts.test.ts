import { describe, expect, it } from 'vitest'
import { actionFor } from './shortcuts'

type Keys = Partial<Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'shiftKey' | 'altKey'>>
const key = (k: Keys) =>
  ({ metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, ...k }) as KeyboardEvent

const mac = { mac: true, modalOpen: false, inTerminal: false }
const linux = { mac: false, modalOpen: false, inTerminal: false }

describe('actionFor', () => {
  it('mod_enter_runs', () => {
    expect(actionFor(key({ key: 'Enter', metaKey: true }), mac)).toBe('run')
    expect(actionFor(key({ key: 'Enter', ctrlKey: true }), linux)).toBe('run')
    // Ctrl is not the modifier on macOS, Cmd is not one elsewhere.
    expect(actionFor(key({ key: 'Enter', ctrlKey: true }), mac)).toBeNull()
    expect(actionFor(key({ key: 'Enter', metaKey: true }), linux)).toBeNull()
  })

  it('mod_shift_enter_submits', () => {
    expect(actionFor(key({ key: 'Enter', metaKey: true, shiftKey: true }), mac)).toBe('submit')
    expect(actionFor(key({ key: 'Enter', ctrlKey: true, shiftKey: true }), linux)).toBe('submit')
  })

  it('mod_comma_and_mod_j', () => {
    expect(actionFor(key({ key: ',', metaKey: true }), mac)).toBe('settings')
    expect(actionFor(key({ key: 'j', metaKey: true }), mac)).toBe('togglePanel')
    expect(actionFor(key({ key: 'J', ctrlKey: true }), linux)).toBe('togglePanel')
    expect(actionFor(key({ key: 'j', metaKey: true, altKey: true }), mac)).toBeNull()
  })

  it('ctrl_enter_in_terminal_on_linux_goes_to_the_shell', () => {
    const ctx = { ...linux, inTerminal: true }
    expect(actionFor(key({ key: 'Enter', ctrlKey: true }), ctx)).toBeNull()
    expect(actionFor(key({ key: 'j', ctrlKey: true }), ctx)).toBeNull()
    expect(actionFor(key({ key: ',', ctrlKey: true }), ctx)).toBe('settings')
  })

  it('cmd_enter_in_terminal_on_mac_runs', () => {
    const ctx = { ...mac, inTerminal: true }
    expect(actionFor(key({ key: 'Enter', metaKey: true }), ctx)).toBe('run')
    expect(actionFor(key({ key: 'j', metaKey: true }), ctx)).toBe('togglePanel')
  })

  it('nothing_while_a_modal_is_open', () => {
    const ctx = { ...mac, modalOpen: true }
    expect(actionFor(key({ key: 'Enter', metaKey: true }), ctx)).toBeNull()
    expect(actionFor(key({ key: ',', metaKey: true }), ctx)).toBeNull()
  })
})
