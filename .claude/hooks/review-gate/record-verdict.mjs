// SubagentStop hook: records a gated agent's verdict for the commit it reviewed.
// Always exits 0: blocking here would make the agent keep going, not stop a PR.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { GATED_AGENTS, approvalsDir, git, isApproving, parseVerdict } from './lib.mjs'

export function recordVerdict({ agent_type, last_assistant_message, cwd }) {
  if (!GATED_AGENTS.includes(agent_type)) return { recorded: false, reason: `${agent_type} is not a gated agent` }
  const verdict = parseVerdict(agent_type, last_assistant_message)
  if (!verdict) return { recorded: false, reason: `${agent_type}: no verdict line with a full commit SHA` }
  const head = git(['rev-parse', 'HEAD'], cwd)
  if (verdict.sha !== head) return { recorded: false, reason: `${agent_type}: verdict is for ${verdict.sha}, HEAD is ${head}` }
  // Only an approval needs a clean tree: a rejection must always void an earlier approval.
  if (isApproving(agent_type, verdict.value) && git(['status', '--porcelain'], cwd) !== '') {
    return { recorded: false, reason: `${agent_type}: the working tree has uncommitted changes` }
  }
  const dir = join(approvalsDir(cwd), head)
  mkdirSync(dir, { recursive: true })
  writeFileSync(join(dir, agent_type), `${verdict.line}\n`)
  return { recorded: true, reason: `${agent_type}: recorded "${verdict.line}"` }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  try {
    const input = JSON.parse(readFileSync(0, 'utf8'))
    const { reason } = recordVerdict(input)
    process.stderr.write(`review gate: ${reason}\n`)
  } catch (err) {
    process.stderr.write(`review gate: could not record the verdict: ${err.message}\n`)
  }
  process.exit(0)
}
