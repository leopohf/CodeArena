const STEPS = [5, 10, 15, 20, 30, 45, 60]

/** Minute choices for the start dialog: up to three steps below `max`, then `max` itself. */
export function minuteOptions(max: number): number[] {
  return [...STEPS.filter((m) => m < max).slice(-3), max]
}
