const STEPS = [5, 10, 15, 20, 30, 45, 60]

/** Minute choices for the start dialog: up to three steps below `max`, then `max` itself. */
export function minuteOptions(max: number): number[] {
  return [...STEPS.filter((m) => m < max).slice(-3), max]
}

/** Seconds a student considers "almost out of time". */
export const URGENT_SECONDS = 5 * 60

/**
 * Seconds left of a `limitMinutes` attempt started at `startedAt` (ms).
 * Computed from timestamps, not ticks, so a sleeping window does not drift.
 */
export function remainingSeconds(startedAt: number, limitMinutes: number, now: number): number {
  return Math.max(0, limitMinutes * 60 - Math.floor((now - startedAt) / 1000))
}

/** `mm:ss`; minutes keep growing past 59 (`75:00`). */
export function formatClock(seconds: number): string {
  const m = Math.floor(seconds / 60)
  const s = seconds % 60
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}
