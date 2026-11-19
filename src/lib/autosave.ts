export type SaveStatus = 'saved' | 'pending' | 'saving' | 'error'

export interface Autosave {
  schedule(code: string): void
  flush(): Promise<void>
  readonly status: SaveStatus
  readonly error: string | null
}

export function createAutosave(
  save: (code: string) => Promise<void>,
  onChange: (status: SaveStatus, error: string | null) => void,
  delayMs = 600,
): Autosave {
  let status: SaveStatus = 'saved'
  let error: string | null = null
  let pending: string | null = null
  let timer: ReturnType<typeof setTimeout> | null = null
  let inflight: Promise<void> | null = null

  function set(next: SaveStatus, message: string | null = null) {
    status = next
    error = message
    onChange(next, message)
  }

  function clearTimer() {
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
  }

  // Saves pending code one at a time. Keeps going while newer code is waiting,
  // unless a debounce timer is already running (it will trigger the next save).
  async function run() {
    while (pending !== null && timer === null) {
      const code = pending
      pending = null
      set('saving')
      try {
        await save(code)
      } catch (e) {
        if (pending === null) pending = code
        set('error', e instanceof Error ? e.message : (e as { message?: string })?.message ?? String(e))
        return
      }
      if (pending === null) set('saved')
      else set('pending')
    }
  }

  function drain(): Promise<void> {
    if (!inflight) {
      inflight = run().finally(() => {
        inflight = null
      })
    }
    return inflight
  }

  return {
    schedule(code) {
      pending = code
      clearTimer()
      timer = setTimeout(() => {
        timer = null
        void drain()
      }, delayMs)
      set('pending')
    },
    async flush() {
      clearTimer()
      await drain()
      if (pending !== null && status !== 'error') await drain()
    },
    get status() {
      return status
    },
    get error() {
      return error
    },
  }
}

/** Saves anything pending; false when the code could not be saved and must not be dropped. */
export async function settle(autosave: Autosave | null): Promise<boolean> {
  if (!autosave) return true
  await autosave.flush()
  return autosave.status !== 'error'
}
