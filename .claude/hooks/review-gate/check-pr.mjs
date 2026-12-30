// PreToolUse hook: blocks creating or merging a PR until the gated agents have
// approved its exact head commit (spec: docs/superpowers/specs/2026-11-29-agent-review-gate-design.md).
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { git, isApproving, latestVerdict, readAssignment, scopeMatches } from './lib.mjs'

// shortcut: commands are matched as text, so shell tricks (variables, quoting, gh
// aliases) can slip past; GitHub branch protection is the real gate when needed.
// Only at the start of a command segment, so text that merely mentions it passes.
const START = String.raw`(?:^|[;&|(]\s*)(?:\S*/)?gh\s+`
const PR_CMD = new RegExp(`${START}pr\\s+(create|new|merge)\\b([^;&|\\n]*)`, 'm')
const API_CMD = new RegExp(`${START}api\\b([^;&|\\n]*)`, 'm')
const VALUE_FLAGS = new Set(['-t', '--subject', '-b', '--body', '-F', '--body-file', '-R', '--repo', '-A', '--author-email', '--match-head-commit'])

function parseMerge(args) {
  const tokens = args.trim().split(/\s+/).filter(Boolean)
  let pr = null
  let matchHead = null
  for (let i = 0; i < tokens.length; i++) {
    const [flag, inline] = tokens[i].split('=')
    if (flag === '--match-head-commit') matchHead = inline ?? tokens[i + 1] ?? null
    if (VALUE_FLAGS.has(flag) && inline === undefined) i++
    else if (!flag.startsWith('-') && pr === null) pr = flag
  }
  return { pr, matchHead, auto: tokens.includes('--auto') }
}

function parseTarget({ tool_name, tool_input = {} }) {
  // Bash is judged by its command; Write/Edit by the file they touch, so docs may name the store.
  const touched = tool_name === 'Bash' ? tool_input.command ?? '' : tool_input.file_path ?? tool_input.notebook_path ?? ''
  if (touched.includes('agent-approvals')) return { action: 'tamper' }
  if (tool_name === 'Bash') {
    const command = tool_input.command ?? ''
    const m = PR_CMD.exec(command)
    if (m && m[1] === 'merge') return { action: 'merge', ...parseMerge(m[2]) }
    if (m) return { action: 'create', pr: null, args: m[2], command }
    const api = API_CMD.exec(command)
    if (api && /pulls/.test(api[1]) && /\/merge\b|-X\s*(POST|PUT|PATCH)|--method\s+(POST|PUT|PATCH)|\s(-f|-F|--field|--raw-field|--input)\b/.test(api[1])) {
      return { action: 'api' }
    }
    return null
  }
  if (/__create_pull_request$/.test(tool_name)) return { action: 'create', pr: null, head: tool_input.head }
  if (/__merge_pull_request$/.test(tool_name)) return { action: 'merge', pr: String(tool_input.pullNumber), matchHead: tool_input.sha ?? null, auto: false }
  return null
}

export function gateTarget(input) {
  const target = parseTarget(input)
  return target && (target.action === 'create' || target.action === 'merge') ? { action: target.action, pr: target.pr } : null
}

function tryGit(args, cwd) {
  try {
    return git(args, cwd)
  } catch {
    return null
  }
}

export function checkGate(input, cwd, prHead) {
  const target = parseTarget(input)
  if (!target) return { allow: true, message: '' }
  if (target.action === 'tamper') {
    return { allow: false, message: 'Agent review gate: only the SubagentStop hook may touch agent-approvals.' }
  }
  if (target.action === 'api') {
    return { allow: false, message: 'Agent review gate: create or merge PRs with gh pr create / gh pr merge, not gh api, so the approvals can be checked.' }
  }

  const problems = []
  let sha
  let branch
  if (target.action === 'create') {
    sha = git(['rev-parse', 'HEAD'], cwd)
    if (git(['status', '--porcelain'], cwd) !== '') problems.push('the working tree has uncommitted changes')
    const upstream = tryGit(['rev-parse', '@{u}'], cwd)
    if (!upstream) problems.push('the branch has no upstream: push it first')
    else if (upstream !== sha) problems.push('HEAD is not pushed: the PR would not contain the approved commit')
    if (/(^|\s)(--head|-H|--repo|-R)(\s|=|$)/.test(target.args ?? '')) {
      problems.push('--head and --repo are not allowed: create the PR from the checked-out, approved branch')
    }
    if (/(?:^|[;&|(]\s*)cd\s|\bgit\s+-C\s/m.test(target.command ?? '')) {
      problems.push('run it from the repository without cd or git -C, so the gate checks the same branch')
    }
    if (target.head !== undefined && target.head !== git(['rev-parse', '--abbrev-ref', 'HEAD'], cwd)) {
      problems.push(`head "${target.head}" is not the checked-out, approved branch`)
    }
    branch = git(['rev-parse', '--abbrev-ref', 'HEAD'], cwd)
  } else {
    const head = prHead(target.pr, cwd)
    sha = head.sha
    branch = head.branch
    if (target.auto) problems.push('--auto is not allowed: later pushes would merge without approval')
    if (target.matchHead !== sha) {
      problems.push(`pin the approved commit: add --match-head-commit ${sha} (MCP: sha)`)
    }
  }

  const assigned = readAssignment(cwd, branch)
  if (!assigned) {
    problems.push(`no reviewers assigned to ${branch}: run node .claude/hooks/review-gate/assign.mjs <agent>...`)
  }
  const status = (assigned ?? []).map((agent) => reviewStatus(cwd, agent, sha))

  const allow = problems.length === 0 && status.every((s) => s.ok)
  const message = [
    `Agent review gate for ${target.action} at ${sha} (${branch}):`,
    ...status.map((s) => `  ${s.text}`),
    ...problems.map((p) => `  ${p}`),
    ...(allow ? [] : ['Run the reviewers listed above on this commit, then try again.']),
  ].join('\n')
  return { allow, message }
}

// An approval counts for `sha` when it is the agent's nearest verdict and nothing in
// the agent's scope changed between the approved commit and `sha`.
function reviewStatus(cwd, agent, sha) {
  const verdict = latestVerdict(cwd, agent, sha)
  if (!verdict) return { ok: false, text: `${agent}: missing` }
  const value = verdict.line.split(': ')[1]?.split(' @ ')[0]
  if (!isApproving(agent, value)) return { ok: false, text: `${agent}: rejected: ${verdict.line}` }
  if (verdict.sha === sha) return { ok: true, text: `${agent}: ok` }
  const changed = scopeMatches(agent, git(['diff', '--name-only', verdict.sha, sha], cwd).split('\n').filter(Boolean))
  if (changed.length) {
    return { ok: false, text: `${agent}: changed since ${verdict.sha.slice(0, 7)}: ${changed.slice(0, 5).join(', ')}` }
  }
  return { ok: true, text: `${agent}: ok (approved ${verdict.sha.slice(0, 7)}; later changes are outside its scope)` }
}

function ghPrHead(pr, cwd) {
  const args = ['pr', 'view', ...(pr ? [pr] : []), '--json', 'headRefOid,headRefName']
  const { headRefOid, headRefName } = JSON.parse(execFileSync('gh', args, { cwd, encoding: 'utf8' }))
  return { sha: headRefOid, branch: headRefName }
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
