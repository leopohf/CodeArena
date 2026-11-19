import { invoke } from '@tauri-apps/api/core'
import type {
  Config,
  ExerciseDetail,
  ExerciseSummary,
  Language,
  RunMode,
  RunReport,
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

export function runSolution(id: string, language: Language, mode: RunMode): Promise<RunReport> {
  return invoke('solution_run', { id, language, mode })
}
