import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createAutosave, settle, type SaveStatus } from './autosave'

describe('createAutosave', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('debounces_to_one_save_with_latest_code', async () => {
    const save = vi.fn().mockResolvedValue(undefined)
    const a = createAutosave(save, vi.fn(), 600)
    a.schedule('a')
    await vi.advanceTimersByTimeAsync(300)
    a.schedule('ab')
    await vi.advanceTimersByTimeAsync(300)
    expect(save).not.toHaveBeenCalled()
    a.schedule('abc')
    await vi.advanceTimersByTimeAsync(600)
    expect(save).toHaveBeenCalledTimes(1)
    expect(save).toHaveBeenCalledWith('abc')
    expect(a.status).toBe('saved')
  })

  it('flush_saves_pending_code_immediately', async () => {
    const save = vi.fn().mockResolvedValue(undefined)
    const a = createAutosave(save, vi.fn(), 600)
    a.schedule('x')
    await a.flush()
    expect(save).toHaveBeenCalledTimes(1)
    expect(save).toHaveBeenCalledWith('x')
    expect(a.status).toBe('saved')
    await vi.advanceTimersByTimeAsync(1000)
    expect(save).toHaveBeenCalledTimes(1)
  })

  it('flush_without_changes_does_not_save', async () => {
    const save = vi.fn().mockResolvedValue(undefined)
    const a = createAutosave(save, vi.fn(), 600)
    await a.flush()
    expect(save).not.toHaveBeenCalled()
    expect(a.status).toBe('saved')
  })

  it('failed_save_reports_error_and_retries_on_flush', async () => {
    const save = vi
      .fn()
      .mockRejectedValueOnce(new Error('disk full'))
      .mockResolvedValue(undefined)
    const a = createAutosave(save, vi.fn(), 600)
    a.schedule('x')
    await vi.advanceTimersByTimeAsync(600)
    expect(a.status).toBe('error')
    expect(a.error).toBe('disk full')
    await a.flush()
    expect(save).toHaveBeenCalledTimes(2)
    expect(save).toHaveBeenLastCalledWith('x')
    expect(a.status).toBe('saved')
    expect(a.error).toBeNull()
  })

  it('saves_never_overlap', async () => {
    let active = 0
    let maxActive = 0
    const release: Array<() => void> = []
    const save = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          active++
          maxActive = Math.max(maxActive, active)
          release.push(() => {
            active--
            resolve()
          })
        }),
    )
    const a = createAutosave(save, vi.fn(), 100)
    a.schedule('one')
    await vi.advanceTimersByTimeAsync(100)
    expect(save).toHaveBeenCalledTimes(1)
    a.schedule('two')
    await vi.advanceTimersByTimeAsync(100)
    expect(save).toHaveBeenCalledTimes(1)
    release[0]()
    await vi.advanceTimersByTimeAsync(0)
    expect(save).toHaveBeenCalledTimes(2)
    expect(save).toHaveBeenLastCalledWith('two')
    release[1]()
    await vi.advanceTimersByTimeAsync(0)
    expect(maxActive).toBe(1)
    expect(a.status).toBe('saved')
  })

  it('status_sequence_pending_saving_saved', async () => {
    const seen: Array<[SaveStatus, string | null]> = []
    const save = vi.fn().mockResolvedValue(undefined)
    const a = createAutosave(save, (s, e) => seen.push([s, e]), 600)
    a.schedule('x')
    await vi.advanceTimersByTimeAsync(600)
    expect(seen).toEqual([
      ['pending', null],
      ['saving', null],
      ['saved', null],
    ])
  })
})

describe('settle', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('settle_is_true_without_an_autosave', async () => {
    expect(await settle(null)).toBe(true)
  })

  it('settle_saves_pending_code_and_is_true', async () => {
    const save = vi.fn().mockResolvedValue(undefined)
    const a = createAutosave(save, vi.fn(), 600)
    a.schedule('x')
    expect(await settle(a)).toBe(true)
    expect(save).toHaveBeenCalledWith('x')
  })

  it('settle_is_false_while_saving_keeps_failing', async () => {
    const save = vi.fn().mockRejectedValue(new Error('disk full'))
    const a = createAutosave(save, vi.fn(), 600)
    a.schedule('x')
    expect(await settle(a)).toBe(false)
    expect(a.status).toBe('error')
    expect(a.error).toBe('disk full')
  })
})
