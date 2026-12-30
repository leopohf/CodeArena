// A fake Tauri backend that runs inside the page. `installTauriMock` is sent
// to the browser as source text (page.addInitScript), so it must not use
// imports or anything outside its own body.
import type { Scenario } from './scenario'

export interface MockCall {
  cmd: string
  args: Record<string, unknown>
}

/** What the page exposes as window.__mock, for the tests to inspect and drive. */
export interface MockHandle {
  scenario: Scenario
  calls: MockCall[]
  /** Sends a message on a Channel passed to a command (by its id). */
  send(channelId: number, message: unknown): void
}

declare global {
  interface Window {
    __mock: MockHandle
    __TAURI_INTERNALS__: unknown
  }
}

export function installTauriMock(scenario: Scenario) {
  const callbacks = new Map<number, (data: unknown) => void>()
  let nextCallback = 1
  // Channel messages carry an index so the frontend can order them.
  const channelIndex = new Map<number, number>()
  const cancelGeneration = new Map<number, () => void>()
  let nextSession = 1

  const calls: MockCall[] = []
  const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T

  /** Channels serialize as objects with an `id`; keep only that id in the log. */
  function loggable(args: Record<string, unknown>): Record<string, unknown> {
    const out: Record<string, unknown> = {}
    for (const [key, value] of Object.entries(args)) {
      const id = (value as { id?: unknown } | null)?.id
      out[key] = value && typeof value === 'object' && typeof id === 'number' && 'onmessage' in value
        ? { channel: id }
        : value
    }
    return out
  }

  function send(channelId: number, message: unknown) {
    const index = channelIndex.get(channelId) ?? 0
    channelIndex.set(channelId, index + 1)
    callbacks.get(channelId)?.({ index, message })
  }

  function handle(cmd: string, args: Record<string, unknown>): unknown {
    const s = scenario
    switch (cmd) {
      case 'config_get':
        return s.config
      case 'exercises_list':
        return s.exercises
      case 'exercise_get': {
        const detail = s.details[args.id as string]
        if (!detail) throw { kind: 'io', message: `No existe el ejercicio ${String(args.id)}` }
        return detail
      }
      case 'solution_read':
        return s.solutions[`${String(args.id)}/${String(args.language)}`] ?? ''
      case 'solution_write':
        s.solutions[`${String(args.id)}/${String(args.language)}`] = args.code as string
        return null
      case 'solution_run': {
        const report = s.reports[args.mode as 'run' | 'submit']
        const timed = args.timed as { usedSec: number; limitSec: number } | null
        const list = (s.attempts[args.id as string] ??= [])
        list.unshift({
          number: list.length + 1,
          date: new Date().toISOString(),
          mode: report.mode,
          language: report.language,
          outcome: report.outcome,
          cases: report.cases.map((c) => ({ number: c.number, status: c.status })),
          passed: report.passed,
          total: report.total,
          score: report.score ?? (report.total ? Math.round((report.passed / report.total) * 100) : 0),
          durationMs: report.durationMs,
          note: null,
          code: s.solutions[`${String(args.id)}/${String(args.language)}`] ?? '',
          timeUsedSec: timed?.usedSec ?? null,
          timeLimitSec: timed?.limitSec ?? null,
        })
        return report
      }
      case 'attempts_list':
        return s.attempts[args.id as string] ?? []
      case 'solution_cancel':
        return null
      case 'config_set_language':
        s.config.language = args.language as Scenario['config']['language']
        return null
      case 'config_set_name':
        s.config.name = (args.name as string).trim()
        return s.config
      case 'config_set_appearance':
        s.config.appearance = {
          ...s.config.appearance,
          theme: args.theme as Scenario['config']['appearance']['theme'],
          monoFont: args.monoFont as Scenario['config']['appearance']['monoFont'],
          fontSize: args.fontSize as number,
        }
        return s.config
      case 'config_set_ai':
        s.config.ai = args.ai as Scenario['config']['ai']
        return s.config
      case 'config_pick_exercises_folder':
      case 'config_pick_java_home':
      case 'config_pick_node':
      case 'config_pick_shell': {
        const patch = s.picked[cmd]
        if (!patch) return null
        s.config = {
          ...s.config,
          ...patch,
          appearance: patch.appearance ? { ...s.config.appearance, ...patch.appearance } : s.config.appearance,
          ai: patch.ai ? { ...s.config.ai, ...patch.ai } : s.config.ai,
        }
        return s.config
      }
      case 'config_clear_tool_path':
        if (args.tool === 'java') delete s.config.javaHome
        else if (args.tool === 'node') delete s.config.nodePath
        return s.config
      case 'config_clear_shell':
        delete s.config.appearance.shell
        return s.config
      case 'progress_get':
        return s.progress
      case 'progress_export':
        return s.exportPath
      case 'environment_status':
        return s.environment
      case 'environment_install_command':
        return `brew install ${String(args.tool)}`
      case 'ai_key_status':
        return s.aiKeys
      case 'ai_key_set':
        s.aiKeys[args.provider as 'anthropic' | 'openai'] = true
        return null
      case 'ai_key_delete':
        s.aiKeys[args.provider as 'anthropic' | 'openai'] = false
        return null
      case 'ai_generate_exercise':
        return s.drafts.exercise
      case 'ai_generate_cases':
        return s.drafts.cases
      case 'ai_cancel':
        cancelGeneration.get(args.generation as number)?.()
        return null
      case 'exercise_create':
        return 'reverse'
      case 'exercise_add_cases': {
        const detail = s.details[args.id as string]
        const draft = args.draft as { cases: unknown[] }
        if (detail) detail.numCases += draft.cases.length
        return null
      }
      case 'ai_test_connection':
        return 'Conexión correcta'
      case 'pty_spawn':
      case 'pty_spawn_script':
        return { session: nextSession++, shell: 'zsh', cwd: '~/Documents/CodeArena' }
      case 'pty_write':
      case 'pty_resize':
      case 'pty_ack':
      case 'pty_kill':
        return null
      default:
        throw { kind: 'io', message: `Command not mocked in tests: ${cmd}` }
    }
  }

  async function invoke(cmd: string, args: Record<string, unknown> = {}) {
    calls.push({ cmd, args: copy(loggable(args)) })
    const delay = scenario.delays[cmd]
    if (delay) {
      const cancelled = await new Promise<boolean>((resolve) => {
        setTimeout(() => resolve(false), delay)
        if (cmd.startsWith('ai_generate_')) {
          cancelGeneration.set(args.generation as number, () => resolve(true))
        }
      })
      if (cancelled) throw { kind: 'cancelled', message: 'Cancelado' }
    }
    const failure = scenario.failures[cmd]
    if (failure) throw failure
    // A copy, as if it had crossed the IPC boundary.
    const result = handle(cmd, args)
    return result === undefined ? null : copy(result)
  }

  window.__TAURI_INTERNALS__ = {
    invoke,
    transformCallback(callback: (data: unknown) => void) {
      const id = nextCallback++
      callbacks.set(id, callback)
      return id
    },
    unregisterCallback(id: number) {
      callbacks.delete(id)
    },
    convertFileSrc: (path: string) => path,
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
  }
  window.__mock = { scenario, calls, send }
}
