import { Channel, invoke } from '@tauri-apps/api/core'
import type {
  AiKeyStatus,
  AiProvider,
  AiSettings,
  Attempt,
  CasesDraft,
  Config,
  EnvironmentStatus,
  EnvironmentTool,
  ExerciseDraft,
  ExerciseDetail,
  ExerciseSummary,
  ExportFormat,
  GenerateRequest,
  GenerationEvent,
  Language,
  MonoFont,
  Progress,
  PtySessionInfo,
  RunMode,
  RunReport,
  TerminalTarget,
  ThemeChoice,
} from './types'

// Commands reject with an AppErrorPayload ({ kind, message }) serialized by Rust.

export function listExercises(): Promise<ExerciseSummary[]> {
  return invoke('exercises_list')
}

export function getConfig(): Promise<Config> {
  return invoke('config_get')
}

export function getExercise(id: string): Promise<ExerciseDetail> {
  return invoke('exercise_get', { id })
}

export function readSolution(id: string, language: Language): Promise<string> {
  return invoke('solution_read', { id, language })
}

export function writeSolution(id: string, language: Language, code: string): Promise<void> {
  return invoke('solution_write', { id, language, code })
}

export function setLanguage(language: Language): Promise<void> {
  return invoke('config_set_language', { language })
}

let lastRun = 0

/** A new id for runSolution, to cancel that run later. */
export function nextRunId(): number {
  lastRun = (lastRun + 1) % 0xffffffff
  return lastRun
}

/** `timed` is null in free mode. */
export function runSolution(
  run: number,
  id: string,
  language: Language,
  mode: RunMode,
  timed: { usedSec: number; limitSec: number } | null,
): Promise<RunReport> {
  return invoke('solution_run', { run, id, language, mode, timed })
}

/** The exercise's run history, newest first. */
export function listAttempts(id: string): Promise<Attempt[]> {
  return invoke('attempts_list', { id })
}

/** Stops a run in progress; its promise rejects with kind "cancelled". */
export function cancelRun(run: number): Promise<void> {
  return invoke('solution_cancel', { run })
}

// Progress (progress/commands.rs).

export function getProgress(): Promise<Progress> {
  return invoke('progress_get')
}

/** Opens a native save dialog; resolves to the written path, or null when cancelled. */
export function exportProgress(format: ExportFormat): Promise<string | null> {
  return invoke('progress_export', { format })
}

// Settings (config/commands.rs). Paths are picked in native dialogs opened
// by Rust; each picker resolves to the new configuration, or null if cancelled.

export function setName(name: string): Promise<Config> {
  return invoke('config_set_name', { name })
}

export function pickExercisesFolder(): Promise<Config | null> {
  return invoke('config_pick_exercises_folder')
}

export function pickJavaHome(): Promise<Config | null> {
  return invoke('config_pick_java_home')
}

export function pickNode(): Promise<Config | null> {
  return invoke('config_pick_node')
}

export function clearToolPath(tool: 'java' | 'node'): Promise<Config> {
  return invoke('config_clear_tool_path', { tool })
}

export function setAppearance(theme: ThemeChoice, monoFont: MonoFont, fontSize: number): Promise<Config> {
  return invoke('config_set_appearance', { theme, monoFont, fontSize })
}

export function pickShell(): Promise<Config | null> {
  return invoke('config_pick_shell')
}

export function clearShell(): Promise<Config> {
  return invoke('config_clear_shell')
}

// Environment (environment/commands.rs).

/** Looks JDK and Node up again and reports their status (can take seconds). */
export function environmentStatus(): Promise<EnvironmentStatus> {
  return invoke('environment_status')
}

/** The exact command the install confirmation shows and then runs. */
export function environmentInstallCommand(tool: EnvironmentTool): Promise<string> {
  return invoke('environment_install_command', { tool })
}

// Terminal (pty/commands.rs). Output arrives as raw bytes (an ArrayBuffer).

/** Opens a shell in an exercise folder, or runs a bundled environment script. */
export function spawnPty(
  target: TerminalTarget,
  cols: number,
  rows: number,
  onOutput: (bytes: Uint8Array) => void,
  onExit: (code: number | null) => void,
): Promise<PtySessionInfo> {
  const output = new Channel<ArrayBuffer>((buffer) => onOutput(new Uint8Array(buffer)))
  const exit = new Channel<number | null>(onExit)
  const channels = { cols, rows, onOutput: output, onExit: exit }
  return target.kind === 'exercise'
    ? invoke('pty_spawn', { id: target.id, ...channels })
    : invoke('pty_spawn_script', { script: target.script, tool: target.tool, ...channels })
}

export function writePty(session: number, data: string): Promise<void> {
  return invoke('pty_write', { session, data })
}

export function resizePty(session: number, cols: number, rows: number): Promise<void> {
  return invoke('pty_resize', { session, cols, rows })
}

/** The terminal has drawn `bytes` of output; the backend pauses reading otherwise. */
export function ackPty(session: number, bytes: number): Promise<void> {
  return invoke('pty_ack', { session, bytes })
}

export function killPty(session: number): Promise<void> {
  return invoke('pty_kill', { session })
}

// AI provider settings. The key only travels frontend -> backend, never back.
export function aiKeySet(provider: AiProvider, key: string): Promise<void> {
  return invoke('ai_key_set', { provider, key })
}

export function aiKeyDelete(provider: AiProvider): Promise<void> {
  return invoke('ai_key_delete', { provider })
}

export function aiKeyStatus(): Promise<AiKeyStatus> {
  return invoke('ai_key_status')
}

export function setAiConfig(ai: AiSettings): Promise<Config> {
  return invoke('config_set_ai', { ai })
}

export function aiTestConnection(): Promise<string> {
  return invoke('ai_test_connection')
}

// AI generation. Progress arrives on a channel; the promise resolves with the draft.
export function generateExercise(
  generation: number,
  request: GenerateRequest,
  onEvent: (event: GenerationEvent) => void,
): Promise<ExerciseDraft> {
  return invoke('ai_generate_exercise', { generation, request, onEvent: new Channel(onEvent) })
}

export function generateCases(
  generation: number,
  id: string,
  count: number,
  onEvent: (event: GenerationEvent) => void,
): Promise<CasesDraft> {
  return invoke('ai_generate_cases', { generation, id, count, onEvent: new Channel(onEvent) })
}

export function aiCancel(generation: number): Promise<void> {
  return invoke('ai_cancel', { generation })
}

export function createExercise(draft: ExerciseDraft): Promise<string> {
  return invoke('exercise_create', { draft })
}

export function addCases(id: string, draft: CasesDraft): Promise<void> {
  return invoke('exercise_add_cases', { id, draft })
}
