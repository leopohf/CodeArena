import { invoke } from '@tauri-apps/api/core'
import type { Config, ResumenEjercicio } from './tipos'

// Los comandos rechazan con un ErrorApp ({ tipo, mensaje }) serializado por Rust.

export function listarEjercicios(): Promise<ResumenEjercicio[]> {
  return invoke('ejercicios_listar')
}

export function obtenerConfig(): Promise<Config> {
  return invoke('config_obtener')
}
