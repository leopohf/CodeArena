import { describe, expect, it } from 'vitest'
import { formatClock, minuteOptions, remainingSeconds } from './timed'

describe('timed', () => {
  it('offers_up_to_three_steps_below_the_max_then_the_max', () => {
    expect(minuteOptions(30)).toEqual([10, 15, 20, 30])
    expect(minuteOptions(45)).toEqual([15, 20, 30, 45])
    expect(minuteOptions(90)).toEqual([30, 45, 60, 90])
  })

  it('short_max_has_fewer_options', () => {
    expect(minuteOptions(10)).toEqual([5, 10])
    expect(minuteOptions(5)).toEqual([5])
    expect(minuteOptions(1)).toEqual([1])
  })

  it('remaining_seconds_counts_down_from_the_start_and_stops_at_zero', () => {
    const start = 1_000_000
    expect(remainingSeconds(start, 30, start)).toBe(1800)
    expect(remainingSeconds(start, 30, start + 999)).toBe(1800)
    expect(remainingSeconds(start, 30, start + 61_000)).toBe(1739)
    expect(remainingSeconds(start, 30, start + 1800_000)).toBe(0)
    expect(remainingSeconds(start, 30, start + 9_999_000)).toBe(0)
  })

  it('formats_the_clock_as_mm_ss', () => {
    expect(formatClock(0)).toBe('00:00')
    expect(formatClock(462)).toBe('07:42')
    expect(formatClock(1800)).toBe('30:00')
    expect(formatClock(4500)).toBe('75:00')
  })
})
