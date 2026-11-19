import { invoke } from '@tauri-apps/api/core'
import type { Config, ExerciseSummary } from './types'

// Commands reject with an AppErrorPayload ({ kind, message }) serialized by Rust.

export function listExercises(): Promise<ExerciseSummary[]> {
  return invoke('exercises_list')
}

export function getConfig(): Promise<Config> {
  return invoke('config_get')
}
