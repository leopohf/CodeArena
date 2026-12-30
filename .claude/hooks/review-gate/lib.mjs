// Shared by the agent review gate hooks (spec: docs/superpowers/specs/2026-11-29-agent-review-gate-design.md).
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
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

// What each reviewer judges. An approval survives later commits that touch none of
// its paths; the reviewer (null) is affected by any change.
const QA_PATHS = [
  'src/', 'src-tauri/src/', 'src-tauri/tests/', 'src-tauri/capabilities/', 'src-tauri/build.rs',
  'src-tauri/Cargo.toml', 'src-tauri/Cargo.lock', 'src-tauri/tauri.conf.json', 'e2e/', 'index.html',
  'package.json', 'pnpm-lock.yaml', 'vite.config.ts', 'playwright.config.ts', 'svelte.config.js', 'tsconfig*',
]
const SECURITY_PATHS = [
  'src/', 'src-tauri/', 'index.html', 'package.json', 'pnpm-lock.yaml',
  '.claude/hooks/', '.claude/settings.json', '.github/workflows/',
]
export const SCOPES = { qa: QA_PATHS, security: SECURITY_PATHS, 'qa-performance': PERF_PATHS, reviewer: null }

function matchesAny(paths, file) {
  return paths.some((p) => (p.endsWith('/') ? file.startsWith(p) : p.endsWith('*') ? file.startsWith(p.slice(0, -1)) : file === p))
}

export function scopeMatches(agent, files) {
  const paths = SCOPES[agent]
  return paths ? files.filter((f) => matchesAny(paths, f)) : files
}

export function perfMatches(files) {
  return files.filter((f) => matchesAny(PERF_PATHS, f))
}

function isAncestor(cwd, sha, head) {
  try {
    git(['merge-base', '--is-ancestor', sha, head], cwd)
    return true
  } catch {
    return false
  }
}

// The agent's verdict nearest to `head` among the commits `head` contains, so a newer
// rejection beats an older approval and verdicts on rewritten history are ignored.
export function latestVerdict(cwd, agent, head) {
  const store = approvalsDir(cwd)
  if (!existsSync(store)) return null
  let best = null
  for (const sha of readdirSync(store)) {
    const file = join(store, sha, agent)
    if (!existsSync(file) || !isAncestor(cwd, sha, head)) continue
    const distance = Number(git(['rev-list', '--count', `${sha}..${head}`], cwd))
    if (!best || distance < best.distance) best = { sha, distance, line: readFileSync(file, 'utf8').trim() }
  }
  return best && { sha: best.sha, line: best.line }
}

// The reviewers the main session assigned to a branch's solution, kept beside the approvals.
function assignmentFile(cwd, branch) {
  return join(resolve(cwd, git(['rev-parse', '--git-common-dir'], cwd)), 'review-assignments', `${encodeURIComponent(branch)}.json`)
}

export function writeAssignment(cwd, branch, agents) {
  if (agents.length === 0) throw new Error('assign at least one reviewer')
  const unknown = agents.filter((a) => !GATED_AGENTS.includes(a))
  if (unknown.length) throw new Error(`not reviewers: ${unknown.join(', ')} (choose from ${GATED_AGENTS.join(', ')})`)
  const file = assignmentFile(cwd, branch)
  mkdirSync(join(file, '..'), { recursive: true })
  writeFileSync(file, `${JSON.stringify([...new Set(agents)])}\n`)
}

export function readAssignment(cwd, branch) {
  const file = assignmentFile(cwd, branch)
  return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : null
}

export function needsPerformance(files) {
  return perfMatches(files).length > 0
}
