// PreToolUse hook: blocks creating or merging a PR until the gated agents have
// approved its exact head commit (spec: docs/superpowers/specs/2026-11-29-agent-review-gate-design.md).
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { git, isApproving, perfMatches, readApprovals } from './lib.mjs'

export function gateTarget({ tool_name, tool_input = {} }) {
  if (tool_name === 'Bash') {
    const m = /\bgh\s+pr\s+(create|merge)\b(.*)/.exec(tool_input.command ?? '')
    if (!m) return null
    if (m[1] === 'create') return { action: 'create', pr: null }
    const pr = m[2].split(/[\s;&|]+/).find((arg) => arg && !arg.startsWith('-')) ?? null
    return { action: 'merge', pr }
  }
  if (/__create_pull_request$/.test(tool_name)) return { action: 'create', pr: null }
  if (/__merge_pull_request$/.test(tool_name)) return { action: 'merge', pr: String(tool_input.pullNumber) }
  return null
}

function tryGit(args, cwd) {
  try {
    return git(args, cwd)
  } catch {
    return null
  }
}

export function checkGate(input, cwd, prHead) {
  const target = gateTarget(input)
  if (!target) return { allow: true, message: '' }

  const problems = []
  let sha
  if (target.action === 'create') {
    sha = git(['rev-parse', 'HEAD'], cwd)
    if (git(['status', '--porcelain'], cwd) !== '') problems.push('the working tree has uncommitted changes')
    const upstream = tryGit(['rev-parse', '@{u}'], cwd)
    if (!upstream) problems.push('the branch has no upstream: push it first')
    else if (upstream !== sha) problems.push('HEAD is not pushed: the PR would not contain the approved commit')
  } else {
    sha = prHead(target.pr, cwd)
  }

  const base = tryGit(['merge-base', 'origin/main', sha], cwd) ?? tryGit(['merge-base', 'main', sha], cwd) ?? 'main'
  const files = git(['diff', '--name-only', base, sha], cwd).split('\n').filter(Boolean)
  const perf = perfMatches(files)
  const required = ['qa', 'security', 'reviewer', ...(perf.length ? ['qa-performance'] : [])]

  const approvals = readApprovals(cwd, sha)
  const status = required.map((agent) => {
    const line = approvals[agent]
    if (!line) return { agent, ok: false, text: `${agent}: missing` }
    const value = line.split(': ')[1]?.split(' @ ')[0]
    return isApproving(agent, value)
      ? { agent, ok: true, text: `${agent}: ok` }
      : { agent, ok: false, text: `${agent}: rejected: ${line}` }
  })

  const allow = problems.length === 0 && status.every((s) => s.ok)
  const message = [
    `Agent review gate for ${target.action} at ${sha}:`,
    ...status.map((s) => `  ${s.text}`),
    ...problems.map((p) => `  ${p}`),
    ...(perf.length ? [`  qa-performance is required by: ${perf.join(', ')}`] : []),
    ...(allow ? [] : ['Run the missing agents on this exact commit, then try again.']),
  ].join('\n')
  return { allow, message }
}

function ghPrHead(pr, cwd) {
  const args = ['pr', 'view', ...(pr ? [pr] : []), '--json', 'headRefOid', '-q', '.headRefOid']
  return execFileSync('gh', args, { cwd, encoding: 'utf8' }).trim()
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  let result
  try {
    const input = JSON.parse(readFileSync(0, 'utf8'))
    result = checkGate(input, input.cwd ?? process.cwd(), ghPrHead)
  } catch (err) {
    // Fail closed: a gate that cannot check must not let the PR through.
    result = { allow: false, message: `Agent review gate could not check this PR: ${err.message}` }
  }
  if (!result.allow) {
    process.stderr.write(`${result.message}\n`)
    process.exit(2)
  }
  process.exit(0)
}
