// Texts about the JDK / Node.js status (environment/detect.rs).
import type { EnvironmentStatus, ToolStatus } from './types'

function javaProblem(s: ToolStatus): string | null {
  if (s.state === 'ok') return null
  const what =
    s.state === 'missing'
      ? 'Falta un JDK'
      : `Java ${s.version ?? ''} es antiguo (se necesita ${s.required} o superior)`
  return `${what}: no podrás ejecutar soluciones en Java.`
}

function nodeProblem(s: ToolStatus): string | null {
  if (s.state === 'ok') return null
  const what =
    s.state === 'missing'
      ? 'Falta Node.js'
      : `Node.js ${s.version ?? ''} es antiguo (se necesita ${s.required} o superior)`
  return `${what}: no podrás ejecutar soluciones en TypeScript.`
}

/** One sentence per tool that is not ready; null when both are. */
export function bannerMessage(s: EnvironmentStatus): string | null {
  const problems = [javaProblem(s.java), nodeProblem(s.node)].filter((p) => p !== null)
  return problems.length ? problems.join(' ') : null
}

export const STATE_LABEL: Record<ToolStatus['state'], string> = {
  ok: 'Listo',
  outdated: 'Versión antigua',
  missing: 'No encontrado',
}
