// Shared by the agent review gate hooks (spec: docs/superpowers/specs/2026-11-29-agent-review-gate-design.md).
import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

export const GATED_AGENTS = ['qa', 'qa-performance', 'security', 'reviewer']

const SHA = '([0-9a-f]{40})'
const PATTERNS = {
  qa: new RegExp(`^QA verdict: (APPROVED|REJECTED) @ ${SHA}\\s*$`, 'gm'),
  'qa-performance': new RegExp(`^Performance verdict: (APPROVED|REJECTED) @ ${SHA}\\s*$`, 'gm'),
  security: new RegExp(`^Security verdict: (APPROVED|REJECTED) @ ${SHA}\\s*$`, 'gm'),
  reviewer: new RegExp(`^Verdict: (MEETS|PARTIALLY MEETS|DOES NOT MEET) @ ${SHA}\\s*$`, 'gm'),
}

export function parseVerdict(agentType, message) {
  const pattern = PATTERNS[agentType]
  if (!pattern || typeof message !== 'string') return null
  const matches = [...message.matchAll(pattern)]
  if (matches.length === 0) return null
  const [line, value, sha] = matches.at(-1)
  return { value, sha, line: line.trim() }
}

export function isApproving(agentType, value) {
  return value === (agentType === 'reviewer' ? 'MEETS' : 'APPROVED')
}

export function git(args, cwd) {
  return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim()
}

// The common dir is shared by every worktree, so approvals made in one are seen by all.
export function approvalsDir(cwd) {
  return join(resolve(cwd, git(['rev-parse', '--git-common-dir'], cwd)), 'agent-approvals')
}

export function readApprovals(cwd, sha) {
  const dir = join(approvalsDir(cwd), sha)
  if (!existsSync(dir)) return {}
  return Object.fromEntries(readdirSync(dir).map((agent) => [agent, readFileSync(join(dir, agent), 'utf8').trim()]))
}

export const PERF_PATHS = [
  'src-tauri/Cargo.toml',
  'src-tauri/Cargo.lock',
  'package.json',
  'pnpm-lock.yaml',
  'src-tauri/tauri.conf.json',
  'src-tauri/src/main.rs',
  'src-tauri/src/lib.rs',
  'src-tauri/src/pty/',
  'src/App.svelte',
  'src/main.ts',
  'src/components/Terminal.svelte',
]

export function perfMatches(files) {
  return files.filter((f) => PERF_PATHS.some((p) => (p.endsWith('/') ? f.startsWith(p) : f === p)))
}

export function needsPerformance(files) {
  return perfMatches(files).length > 0
}
