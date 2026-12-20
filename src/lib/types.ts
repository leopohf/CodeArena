// Values exactly as they appear in exercise.yaml (in English).
export type Difficulty = 'easy' | 'medium' | 'hard'

export type Language = 'java' | 'typescript'

export interface ExerciseSummary {
  id: string
  title: string
  topic: string
  difficulty: Difficulty | null
  numCases: number
  /** Solving time for timed mode; null when the exercise cannot be read. */
  maxMinutes: number | null
  errors: string[]
}

export interface ExerciseDetail {
  id: string
  title: string
  topic: string
  difficulty: Difficulty
  statement: string
  numCases: number
}

export type ThemeChoice = 'system' | 'dark' | 'light'
export type MonoFont = 'jetbrains' | 'system'

// Mirror of config/appearance.rs.
export interface Appearance {
  theme: ThemeChoice
  monoFont: MonoFont
  /** Editor and terminal, in px (11–24). */
  fontSize: number
  shell?: string
}

export type AiProvider = 'anthropic' | 'openai'

export interface AiSettings {
  provider: AiProvider
  model: string
  baseUrl: string
  /** null = the provider's default. */
  temperature: number | null
}

export interface AiKeyStatus {
  anthropic: boolean
  openai: boolean
}

export interface Config {
  exercisesFolder: string
  language: Language
  name?: string
  javaHome?: string
  nodePath?: string
  appearance: Appearance
  ai: AiSettings
}

export interface AppErrorPayload {
  kind: 'io' | 'config' | 'validation' | 'cancelled'
  message: string
}

export const DIFFICULTY_LABEL: Record<Difficulty, string> = {
  easy: 'Fácil',
  medium: 'Media',
  hard: 'Difícil',
}

export const LANGUAGE_LABEL: Record<Language, string> = {
  java: 'Java',
  typescript: 'TypeScript',
}

export const SOLUTION_FILE: Record<Language, string> = {
  java: 'Solution.java',
  typescript: 'solution.ts',
}

// Mirrors of the Rust run report (execution/report.rs).
export type RunMode = 'run' | 'submit'

export type Outcome = 'completed' | 'compile_error' | 'timed_out'

export type CaseStatus = 'passed' | 'failed' | 'error' | 'timeout' | 'not_run'

export interface CaseResult {
  /** 1-based position in exercise.yaml. */
  number: number
  hidden: boolean
  input: string | null
  expected: string | null
  actual: string | null
  status: CaseStatus
  message: string | null
  ms: number | null
}

export interface RunReport {
  mode: RunMode
  language: Language
  outcome: Outcome
  compileOutput: string | null
  cases: CaseResult[]
  passed: number
  total: number
  /** Only for submissions. */
  score: number | null
  durationMs: number
  output: string
  outputTruncated: boolean
  /** Hidden cases are shown because of five failed submissions. */
  revealed: boolean
  /** The submission ran but could not be saved in the history. */
  progressError: string | null
}

// Mirror of an entry of the run history (attempts_list), newest first.
export interface Attempt {
  /** 1-based per exercise. */
  number: number
  /** RFC 3339. */
  date: string
  mode: RunMode
  language: Language
  outcome: Outcome
  cases: { number: number; status: CaseStatus }[]
  passed: number
  total: number
  /** 0-100. */
  score: number
  durationMs: number
  note: string | null
  code: string
  timeUsedSec: number | null
  timeLimitSec: number | null
}

// Mirror of the progress log (progress/store.rs). Same shape as on disk,
// so `duration_ms` stays in snake_case.
export interface Submission {
  exercise: string
  title: string
  /** RFC 3339, UTC. */
  date: string
  language: Language
  passed: number
  total: number
  score: number
  duration_ms: number
}

export interface Progress {
  version: number
  /** Oldest first. */
  submissions: Submission[]
  /** Where an unreadable history was set aside, if that happened. */
  recovered_from: string | null
}

export type ExportFormat = 'json' | 'yaml'

// Mirror of environment/detect.rs.
export interface ToolStatus {
  state: 'ok' | 'missing' | 'outdated'
  path: string | null
  version: string | null
  /** "17" or "22.18". */
  required: string
  /** Spanish, ready to show. */
  message: string
}

export interface EnvironmentStatus {
  java: ToolStatus
  node: ToolStatus
}

export type EnvironmentTool = 'java' | 'node' | 'all'

/** What a terminal runs: a shell in an exercise folder, or a bundled script. */
export type TerminalTarget =
  | { kind: 'exercise'; id: string }
  | { kind: 'script'; script: 'check' | 'install'; tool: EnvironmentTool }

// Mirror of PtySessionInfo (pty/commands.rs).
export interface PtySessionInfo {
  session: number
  /** Shell program name, e.g. "zsh". */
  shell: string
  /** Display path, "~/…" when under the home folder. */
  cwd: string
}

// AI generation (ai/generate.rs). `exercise` keeps exercise.yaml's field names.
export interface GenerateRequest {
  topic: string
  difficulty: Difficulty
  description?: string
}

export type GenerationStage = 'requesting' | 'validating' | 'running_reference'

export type GenerationEvent =
  | { kind: 'text'; text: string }
  | { kind: 'stage'; stage: GenerationStage }

export interface ReferenceCode {
  language: Language
  code: string
}

export interface TestCase {
  input: unknown[]
  expected: unknown
  visible: boolean
}

export interface ExerciseFile {
  version: 1
  title: string
  topic: string
  difficulty: Difficulty
  statement: string
  function: { name: string; parameters: { name: string; type: string }[]; returns: string }
  time_limit_ms: number | null
  /** Omitted by the backend when the file does not set it. */
  max_minutes?: number
  templates: { java: string | null; typescript: string | null } | null
  cases: TestCase[]
}

export interface ExerciseDraft {
  exercise: ExerciseFile
  reference: ReferenceCode
  discarded: string[]
}

export interface CasesDraft {
  cases: TestCase[]
  reference: ReferenceCode | null
  discarded: string[]
}
