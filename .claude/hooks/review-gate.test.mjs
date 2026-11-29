import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { execFileSync } from 'node:child_process'
import { gateTarget, checkGate } from './review-gate.mjs'
import { recordVerdict } from './record-verdict.mjs'
import { makeRepo } from './fixture.mjs'

const bash = (command) => ({ tool_name: 'Bash', tool_input: { command } })
const CREATE = bash('gh pr create --fill')
const noPr = () => { throw new Error('prHead must not be called for create') }

// A repo whose main is pushed to a bare remote, plus a pushed feature branch.
function pushedRepo(featureFile = 'src/lib/x.ts') {
  const r = makeRepo()
  const remote = mkdtempSync(join(tmpdir(), 'gate-remote-'))
  execFileSync('git', ['init', '-q', '--bare', remote])
  r.git('remote', 'add', 'origin', remote)
  r.git('push', '-q', '-u', 'origin', 'main')
  r.git('switch', '-q', '-c', 'feature')
  r.commit(featureFile, 'change\n')
  r.git('push', '-q', '-u', 'origin', 'feature')
  return r
}

function approve(r, agents, sha = r.sha()) {
  const lines = {
    qa: `QA verdict: APPROVED @ ${sha}`,
    security: `Security verdict: APPROVED @ ${sha}`,
    reviewer: `Verdict: MEETS @ ${sha}`,
    'qa-performance': `Performance verdict: APPROVED @ ${sha}`,
  }
  for (const a of agents) assert.equal(recordVerdict({ agent_type: a, last_assistant_message: lines[a], cwd: r.dir }).recorded, true)
}

test('gateTarget', () => {
  assert.deepEqual(gateTarget(bash('git push && gh pr create --fill')), { action: 'create', pr: null })
  assert.deepEqual(gateTarget(bash('gh pr merge 12 --squash')), { action: 'merge', pr: '12' })
  assert.deepEqual(gateTarget(bash('gh pr merge --squash')), { action: 'merge', pr: null })
  assert.equal(gateTarget(bash('gh pr view 12')), null)
  assert.equal(gateTarget(bash('git status')), null)
  assert.deepEqual(gateTarget({ tool_name: 'mcp__github__merge_pull_request', tool_input: { pullNumber: 7 } }), { action: 'merge', pr: '7' })
  assert.deepEqual(gateTarget({ tool_name: 'mcp__github__create_pull_request', tool_input: {} }), { action: 'create', pr: null })
  assert.equal(gateTarget({ tool_name: 'mcp__github__get_me', tool_input: {} }), null)
})

test('lets unrelated tools through', () => {
  assert.equal(checkGate(bash('git status'), '/nonexistent', noPr).allow, true)
})

test('blocks create without approvals', () => {
  const r = pushedRepo()
  const res = checkGate(CREATE, r.dir, noPr)
  assert.equal(res.allow, false)
  assert.match(res.message, /qa: missing/)
  assert.match(res.message, new RegExp(r.sha()))
})

test('allows create with three approvals', () => {
  const r = pushedRepo()
  approve(r, ['qa', 'security', 'reviewer'])
  assert.equal(checkGate(CREATE, r.dir, noPr).allow, true)
})

test('blocks create when HEAD not pushed', () => {
  const r = pushedRepo()
  r.commit('src/lib/y.ts', 'more\n')
  approve(r, ['qa', 'security', 'reviewer'])
  const res = checkGate(CREATE, r.dir, noPr)
  assert.equal(res.allow, false)
  assert.match(res.message, /not pushed/)
})

test('blocks create when tree dirty', () => {
  const r = pushedRepo()
  approve(r, ['qa', 'security', 'reviewer'])
  writeFileSync(join(r.dir, 'README.md'), 'dirty\n')
  const res = checkGate(CREATE, r.dir, noPr)
  assert.equal(res.allow, false)
  assert.match(res.message, /uncommitted/)
})

test('blocks on a rejected approval', () => {
  const r = pushedRepo()
  approve(r, ['qa', 'reviewer'])
  recordVerdict({ agent_type: 'security', last_assistant_message: `Security verdict: REJECTED @ ${r.sha()}`, cwd: r.dir })
  const res = checkGate(CREATE, r.dir, noPr)
  assert.equal(res.allow, false)
  assert.match(res.message, /security: rejected/)
})

test('requires performance when Cargo.lock changed', () => {
  const r = pushedRepo('src-tauri/Cargo.lock')
  approve(r, ['qa', 'security', 'reviewer'])
  const res = checkGate(CREATE, r.dir, noPr)
  assert.equal(res.allow, false)
  assert.match(res.message, /qa-performance: missing/)
  assert.match(res.message, /src-tauri\/Cargo\.lock/)
  approve(r, ['qa-performance'])
  assert.equal(checkGate(CREATE, r.dir, noPr).allow, true)
})

test('merge uses the PR head', () => {
  const r = pushedRepo()
  const approved = r.sha()
  approve(r, ['qa', 'security', 'reviewer'])
  const merge = bash('gh pr merge 3 --squash')
  assert.equal(checkGate(merge, r.dir, (pr) => (assert.equal(pr, '3'), approved)).allow, true)
  const other = r.commit('src/lib/z.ts', 'later\n')
  const res = checkGate(merge, r.dir, () => other)
  assert.equal(res.allow, false)
  assert.match(res.message, new RegExp(other))
})
