import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { execFileSync } from 'node:child_process'
import { gateTarget, checkGate } from '../check-pr.mjs'
import { recordVerdict } from '../record-verdict.mjs'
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
  assert.equal(checkGate(bash(`gh pr merge 3 --squash --match-head-commit ${approved}`), r.dir, (pr) => (assert.equal(pr, '3'), approved)).allow, true)
  const other = r.commit('src/lib/z.ts', 'later\n')
  const res = checkGate(merge, r.dir, () => other)
  assert.equal(res.allow, false)
  assert.match(res.message, new RegExp(other))
})

test('Write and Edit are judged by the file they touch, not by their content', () => {
  const store = 'agent-' + 'approvals'
  const write = (file_path, content) => ({ tool_name: 'Write', tool_input: { file_path, content } })
  assert.equal(checkGate(write('/r/.claude/hooks/README.md', `verdicts live in .git/${store}/`), '/nonexistent', noPr).allow, true)
  assert.equal(checkGate({ tool_name: 'Edit', tool_input: { file_path: `/r/.git/${store}/x/qa`, old_string: 'a', new_string: 'b' } }, '/nonexistent', noPr).allow, false)
})

test('blocks tools that touch the approvals store', () => {
  assert.equal(checkGate(bash('echo x > .git/agent-approvals/abc/qa'), '/nonexistent', noPr).allow, false)
  assert.equal(checkGate({ tool_name: 'Write', tool_input: { file_path: '/r/.git/agent-approvals/abc/qa', content: 'x' } }, '/nonexistent', noPr).allow, false)
  assert.equal(checkGate({ tool_name: 'Write', tool_input: { file_path: '/r/src/a.ts', content: 'x' } }, '/nonexistent', noPr).allow, true)
})

test('a rejection on a dirty tree still replaces an approval', () => {
  const r = pushedRepo()
  approve(r, ['qa', 'security', 'reviewer'])
  writeFileSync(join(r.dir, 'new.test.ts'), 'pending\n')
  assert.equal(recordVerdict({ agent_type: 'qa', last_assistant_message: `QA verdict: REJECTED @ ${r.sha()}`, cwd: r.dir }).recorded, true)
  rmSync(join(r.dir, 'new.test.ts'))
  const res = checkGate(CREATE, r.dir, noPr)
  assert.equal(res.allow, false)
  assert.match(res.message, /qa: rejected/)
})

test('gates gh pr new and PR-changing gh api calls', () => {
  assert.deepEqual(gateTarget(bash('gh pr new --fill')), { action: 'create', pr: null })
  assert.equal(checkGate(bash('gh api repos/o/r/pulls -f head=x -f base=main'), '/nonexistent', noPr).allow, false)
  assert.equal(checkGate(bash('gh api -X PUT repos/o/r/pulls/3/merge'), '/nonexistent', noPr).allow, false)
  assert.equal(checkGate(bash('gh api repos/o/r/pulls/3'), '/nonexistent', noPr).allow, true)
})

test('blocks create for another branch, repo or directory', () => {
  const r = pushedRepo()
  approve(r, ['qa', 'security', 'reviewer'])
  for (const cmd of ['gh pr create --head other --fill', 'gh pr create -H other', 'gh pr create -R o/r', 'cd ../x && gh pr create', 'git -C ../x push && gh pr create']) {
    assert.equal(checkGate(bash(cmd), r.dir, noPr).allow, false, cmd)
  }
  const mcp = (head) => ({ tool_name: 'mcp__github__create_pull_request', tool_input: { head, base: 'main' } })
  assert.equal(checkGate(mcp('feature'), r.dir, noPr).allow, true)
  assert.equal(checkGate(mcp('other'), r.dir, noPr).allow, false)
})

test('merge must pin the approved head commit and never auto-merge', () => {
  const r = pushedRepo()
  const sha = r.sha()
  approve(r, ['qa', 'security', 'reviewer'])
  const head = () => sha
  assert.equal(checkGate(bash(`gh pr merge 3 --squash --match-head-commit ${sha}`), r.dir, head).allow, true)
  assert.equal(checkGate(bash(`gh pr merge --match-head-commit ${sha} 3`), r.dir, (pr) => (assert.equal(pr, '3'), sha)).allow, true)
  assert.equal(checkGate(bash('gh pr merge 3 --squash'), r.dir, head).allow, false)
  assert.equal(checkGate(bash(`gh pr merge 3 --auto --match-head-commit ${sha}`), r.dir, head).allow, false)
  const mcpMerge = (extra) => ({ tool_name: 'mcp__github__merge_pull_request', tool_input: { pullNumber: 3, ...extra } })
  assert.equal(checkGate(mcpMerge({ sha }), r.dir, head).allow, true)
  assert.equal(checkGate(mcpMerge({}), r.dir, head).allow, false)
})

test('mentions of the commands in text are not gated', () => {
  assert.equal(gateTarget(bash('git commit -m "docs: how gh pr create is gated"')), null)
  assert.equal(gateTarget(bash('grep -rn "gh pr merge" .')), null)
  assert.deepEqual(gateTarget(bash('git push && gh pr create --fill')), { action: 'create', pr: null })
})
