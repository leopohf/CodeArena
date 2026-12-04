// SubagentStop hook: records a gated agent's verdict for the commit it reviewed.
// Always exits 0: blocking here would make the agent keep going, not stop a PR.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { GATED_AGENTS, approvalsDir, git, isApproving, parseVerdict } from './lib.mjs'

// The agent's own words, newest first: its text replies and the report it hands back
// through SubagentHandback. Other tool calls are skipped, so echoing a verdict line
// in a command does not count.
function* reports(last, transcriptPath) {
  yield last
  if (!transcriptPath || !existsSync(transcriptPath)) return
  const entries = readFileSync(transcriptPath, 'utf8').trim().split('\n').reverse()
  for (const raw of entries) {
    let entry
    try {
      entry = JSON.parse(raw)
    } catch {
      continue
    }
    if (entry.type !== 'assistant' || !Array.isArray(entry.message?.content)) continue
    for (const part of [...entry.message.content].reverse()) {
      if (part.type === 'text') yield part.text
      if (part.type === 'tool_use' && part.name === 'SubagentHandback') yield part.input?.message
    }
  }
}

export function recordVerdict({ agent_type, last_assistant_message, agent_transcript_path, cwd }) {
  if (!GATED_AGENTS.includes(agent_type)) return { recorded: false, reason: `${agent_type} is not a gated agent` }
  let verdict = null
  for (const text of reports(last_assistant_message, agent_transcript_path)) {
    verdict = parseVerdict(agent_type, text)
    if (verdict) break
  }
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
