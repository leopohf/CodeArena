import { describe, expect, it } from 'vitest'
import { minuteOptions } from './timed'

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
})
