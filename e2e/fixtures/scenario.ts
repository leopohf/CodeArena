// Data the fake backend serves. Each test starts from defaultScenario() and
// changes only what it needs, so the shapes stay those of src/lib/types.ts.
import type {
  AiKeyStatus,
  AppErrorPayload,
  Attempt,
  CasesDraft,
  Config,
  EnvironmentStatus,
  ExerciseDetail,
  ExerciseDraft,
  ExerciseSummary,
  Progress,
  RunReport,
} from '../../src/lib/types'

export interface Scenario {
  config: Config
  exercises: ExerciseSummary[]
  details: Record<string, ExerciseDetail>
  /** Key: `${id}/${language}`. Updated by solution_write. */
  solutions: Record<string, string>
  progress: Progress
  /** Run history per exercise id, newest first. solution_run adds to it. */
  attempts: Record<string, Attempt[]>
  environment: EnvironmentStatus
  /** What solution_run returns for each mode. */
  reports: { run: RunReport; submit: RunReport }
  /** Path progress_export resolves to; null = the dialog was cancelled. */
  exportPath: string | null
  aiKeys: AiKeyStatus
  drafts: { exercise: ExerciseDraft; cases: CasesDraft }
  /** What a `config_pick_*` command changes; absent means the dialog was cancelled. */
  picked: Record<string, Partial<Config>>
  /** Commands that reject with this payload instead of answering. */
  failures: Record<string, AppErrorPayload>
  /** Commands that answer only after this many ms. */
  delays: Record<string, number>
}

const ok = (path: string, version: string, required: string) => ({
  state: 'ok' as const,
  path,
  version,
  required,
  message: '',
})

export function defaultScenario(): Scenario {
  return {
    config: {
      exercisesFolder: '/Users/test/Documents/CodeArena',
      language: 'java',
      name: 'Ana',
      appearance: { theme: 'dark', monoFont: 'jetbrains', fontSize: 14 },
      ai: { provider: 'anthropic', model: 'claude-sonnet-5-5', baseUrl: '', temperature: null },
    },
    exercises: [
      { id: 'two-sum', title: 'Suma de dos', topic: 'Arreglos', difficulty: 'easy', numCases: 4, maxMinutes: 10, errors: [] },
      { id: 'reverse', title: 'Invertir cadena', topic: 'Cadenas', difficulty: 'medium', numCases: 3, maxMinutes: 30, errors: [] },
      { id: 'paths', title: 'Caminos en grafo', topic: 'Grafos', difficulty: 'hard', numCases: 5, maxMinutes: 45, errors: [] },
      {
        id: 'broken',
        title: 'broken',
        topic: '',
        difficulty: null,
        numCases: 0,
        maxMinutes: null,
        errors: ['exercise.yaml: falta el campo "title"'],
      },
    ],
    details: {
      'two-sum': {
        id: 'two-sum',
        title: 'Suma de dos',
        topic: 'Arreglos',
        difficulty: 'easy',
        statement: 'Devuelve los **índices** de los dos números que suman `target`.',
        numCases: 4,
      },
      reverse: {
        id: 'reverse',
        title: 'Invertir cadena',
        topic: 'Cadenas',
        difficulty: 'medium',
        statement: 'Invierte la cadena recibida.',
        numCases: 3,
      },
    },
    solutions: {
      'two-sum/java': 'class Solution {\n  int[] twoSum(int[] nums, int target) {\n    return null;\n  }\n}\n',
      'two-sum/typescript': 'export function twoSum(nums: number[], target: number): number[] {\n  return []\n}\n',
      'reverse/java': 'class Solution {}\n',
      'reverse/typescript': '',
    },
    progress: {
      version: 1,
      submissions: [
        {
          exercise: 'reverse',
          title: 'Invertir cadena',
          date: '2026-11-20T10:00:00Z',
          language: 'java',
          passed: 1,
          total: 3,
          score: 33,
          duration_ms: 120,
        },
        {
          exercise: 'two-sum',
          title: 'Suma de dos',
          date: '2026-11-21T10:00:00Z',
          language: 'java',
          passed: 4,
          total: 4,
          score: 100,
          duration_ms: 80,
        },
      ],
      recovered_from: null,
    },
    attempts: {
      'two-sum': [
        {
          number: 3,
          date: '2020-11-18T12:00:00Z',
          mode: 'submit',
          language: 'java',
          outcome: 'completed',
          cases: [1, 2, 3, 4].map((number) => ({ number, status: 'passed' as const })),
          passed: 4,
          total: 4,
          score: 100,
          durationMs: 80,
          note: null,
          code: 'class Solution {}',
          timeUsedSec: 125,
          timeLimitSec: 600,
        },
        {
          number: 2,
          date: '2020-11-17T12:00:00Z',
          mode: 'run',
          language: 'java',
          outcome: 'completed',
          cases: [
            { number: 1, status: 'passed' },
            { number: 2, status: 'failed' },
          ],
          passed: 1,
          total: 2,
          score: 50,
          durationMs: 34,
          note: 'El caso 2 devuelve [0,0].',
          code: 'class Solution {}',
          timeUsedSec: null,
          timeLimitSec: null,
        },
        {
          number: 1,
          date: '2020-11-16T12:00:00Z',
          mode: 'run',
          language: 'java',
          outcome: 'compile_error',
          cases: [
            { number: 1, status: 'not_run' },
            { number: 2, status: 'not_run' },
          ],
          passed: 0,
          total: 2,
          score: 0,
          durationMs: 5,
          note: 'Solution.java:3: error',
          code: 'class Solution {',
          timeUsedSec: null,
          timeLimitSec: null,
        },
      ],
    },
    environment: {
      java: ok('/usr/bin/java', '21.0.2', '17'),
      node: ok('/usr/local/bin/node', '22.18.0', '22.18'),
    },
    reports: {
      run: {
        mode: 'run',
        language: 'java',
        outcome: 'completed',
        compileOutput: null,
        cases: [
          { number: 1, hidden: false, input: '[2,7,11,15], 9', expected: '[0,1]', actual: '[0,1]', status: 'passed', message: null, ms: 3 },
          { number: 2, hidden: false, input: '[3,2,4], 6', expected: '[1,2]', actual: '[0,0]', status: 'failed', message: null, ms: 2 },
        ],
        passed: 1,
        total: 2,
        score: null,
        durationMs: 34,
        output: 'depurando...\n',
        outputTruncated: false,
        revealed: false,
        progressError: null,
      },
      submit: {
        mode: 'submit',
        language: 'java',
        outcome: 'completed',
        compileOutput: null,
        cases: [
          { number: 1, hidden: false, input: '[2,7,11,15], 9', expected: '[0,1]', actual: '[0,1]', status: 'passed', message: null, ms: 3 },
          { number: 2, hidden: false, input: '[3,2,4], 6', expected: '[1,2]', actual: '[1,2]', status: 'passed', message: null, ms: 2 },
          { number: 3, hidden: true, input: null, expected: null, actual: null, status: 'passed', message: null, ms: 2 },
          { number: 4, hidden: true, input: null, expected: null, actual: null, status: 'passed', message: null, ms: 1 },
        ],
        passed: 4,
        total: 4,
        score: 100,
        durationMs: 1250,
        output: '',
        outputTruncated: false,
        revealed: false,
        progressError: null,
      },
    },
    exportPath: '/Users/test/Downloads/progreso.json',
    aiKeys: { anthropic: false, openai: false },
    drafts: {
      exercise: {
        exercise: {
          version: 1,
          title: 'Contar vocales',
          topic: 'Cadenas',
          difficulty: 'easy',
          statement: 'Cuenta las **vocales**.',
          function: {
            name: 'countVowels',
            parameters: [{ name: 'text', type: 'string' }],
            returns: 'int',
          },
          time_limit_ms: 2000,
          templates: {
            java: 'public class Solution {\n  public static int countVowels(String text) {\n    return 0;\n  }\n}\n',
            typescript: 'export function countVowels(text: string): number {\n  return 0\n}\n',
          },
          cases: [
            { input: ['hola'], expected: 2, visible: true },
            { input: ['xyz'], expected: 0, visible: true },
          ],
        },
        reference: {
          language: 'typescript',
          code: 'export function countVowels(text: string): number {\n  return (text.match(/[aeiou]/gi) ?? []).length\n}\n',
        },
        discarded: ['Caso 3: tipo incorrecto'],
      },
      cases: {
        cases: [
          { input: [[1, 2], 3], expected: [0, 1], visible: true },
          { input: [[5, 5], 10], expected: [0, 1], visible: false },
        ],
        reference: null,
        discarded: [],
      },
    },
    picked: {},
    failures: {},
    delays: {},
  }
}
