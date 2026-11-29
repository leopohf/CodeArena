import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { parseVerdict, approvalsDir, readApprovals, needsPerformance } from '../lib.mjs'
import { recordVerdict } from '../record-verdict.mjs'
import { makeRepo } from './fixture.mjs'

const SHA = 'a'.repeat(40)

test('parses each agent line', () => {
  assert.deepEqual(
    parseVerdict('qa', `report\nQA verdict: APPROVED @ ${SHA}`),
    { value: 'APPROVED', sha: SHA, line: `QA verdict: APPROVED @ ${SHA}` },
  )
  assert.equal(parseVerdict('qa-performance', `Performance verdict: REJECTED @ ${SHA}`).value, 'REJECTED')
  assert.equal(parseVerdict('security', `Security verdict: APPROVED @ ${SHA}`).value, 'APPROVED')
  assert.equal(parseVerdict('reviewer', `Verdict: PARTIALLY MEETS @ ${SHA}`).value, 'PARTIALLY MEETS')
  assert.equal(parseVerdict('reviewer', `Verdict: MEETS @ ${SHA}`).value, 'MEETS')
})

test('ignores other agents lines', () => {
  assert.equal(parseVerdict('reviewer', `QA verdict: APPROVED @ ${SHA}`), null)
  assert.equal(parseVerdict('dev-frontend', `QA verdict: APPROVED @ ${SHA}`), null)
})

test('rejects short or uppercase sha', () => {
  assert.equal(parseVerdict('qa', 'QA verdict: APPROVED @ 3f71961'), null)
  assert.equal(parseVerdict('qa', `QA verdict: APPROVED @ ${'A'.repeat(40)}`), null)
})

test('last line wins', () => {
  const msg = `QA verdict: REJECTED @ ${SHA}\nfixed\nQA verdict: APPROVED @ ${SHA}`
  assert.equal(parseVerdict('qa', msg).value, 'APPROVED')
})

test('records when sha is HEAD and tree clean', () => {
  const r = makeRepo()
  const line = `QA verdict: APPROVED @ ${r.sha()}`
  const res = recordVerdict({ agent_type: 'qa', last_assistant_message: line, cwd: r.dir })
  assert.equal(res.recorded, true)
  assert.equal(readFileSync(join(approvalsDir(r.dir), r.sha(), 'qa'), 'utf8').trim(), line)
})

test('does not record for a different sha', () => {
  const r = makeRepo()
  const res = recordVerdict({ agent_type: 'qa', last_assistant_message: `QA verdict: APPROVED @ ${SHA}`, cwd: r.dir })
  assert.equal(res.recorded, false)
  assert.match(res.reason, /HEAD/)
  assert.equal(existsSync(join(approvalsDir(r.dir), SHA)), false)
})

test('does not record on a dirty tree', () => {
  const r = makeRepo()
  writeFileSync(join(r.dir, 'README.md'), 'changed\n')
  const res = recordVerdict({ agent_type: 'qa', last_assistant_message: `QA verdict: APPROVED @ ${r.sha()}`, cwd: r.dir })
  assert.equal(res.recorded, false)
  assert.match(res.reason, /uncommitted/)
  assert.deepEqual(readApprovals(r.dir, r.sha()), {})
})

test('does not record agents outside the gate', () => {
  const r = makeRepo()
  const res = recordVerdict({ agent_type: 'dev-backend', last_assistant_message: `QA verdict: APPROVED @ ${r.sha()}`, cwd: r.dir })
  assert.equal(res.recorded, false)
  assert.deepEqual(readApprovals(r.dir, r.sha()), {})
})

test('re-review replaces', () => {
  const r = makeRepo()
  recordVerdict({ agent_type: 'qa', last_assistant_message: `QA verdict: APPROVED @ ${r.sha()}`, cwd: r.dir })
  recordVerdict({ agent_type: 'qa', last_assistant_message: `QA verdict: REJECTED @ ${r.sha()}`, cwd: r.dir })
  assert.equal(readApprovals(r.dir, r.sha()).qa, `QA verdict: REJECTED @ ${r.sha()}`)
})

test('worktree records into the common dir', () => {
  const r = makeRepo()
  const wt = join(r.dir, '..', `${r.dir.split('/').pop()}-wt`)
  r.git('worktree', 'add', '-q', '--detach', wt)
  const res = recordVerdict({ agent_type: 'security', last_assistant_message: `Security verdict: APPROVED @ ${r.sha()}`, cwd: wt })
  assert.equal(res.recorded, true)
  assert.equal(readApprovals(r.dir, r.sha()).security, `Security verdict: APPROVED @ ${r.sha()}`)
})

test('needsPerformance', () => {
  assert.equal(needsPerformance(['src-tauri/src/pty/mod.rs']), true)
  assert.equal(needsPerformance(['src/screens/ExerciseList.svelte']), false)
  assert.equal(needsPerformance(['package.json']), true)
  assert.equal(needsPerformance(['docs/package.json']), false)
})

// Real subagents hand their report back through a SubagentHandback tool call,
// so the verdict is in the transcript, not in last_assistant_message.
function transcript(r, entries) {
  const file = join(r.dir, '..', `${r.dir.split('/').pop()}-agent.jsonl`)
  writeFileSync(file, entries.map((content) => JSON.stringify({ type: 'assistant', message: { role: 'assistant', content } })).join('\n') + '\n')
  return file
}

test('reads the verdict from the SubagentHandback message in the transcript', () => {
  const r = makeRepo()
  const line = `QA verdict: APPROVED @ ${r.sha()}`
  const path = transcript(r, [
    [{ type: 'text', text: 'working' }],
    [{ type: 'tool_use', name: 'SubagentHandback', input: { message: `report\n${line}` } }],
  ])
  const res = recordVerdict({ agent_type: 'qa', last_assistant_message: '', agent_transcript_path: path, cwd: r.dir })
  assert.equal(res.recorded, true)
  assert.equal(readApprovals(r.dir, r.sha()).qa, line)
})

test('ignores verdict text inside other tool calls', () => {
  const r = makeRepo()
  const path = transcript(r, [
    [{ type: 'tool_use', name: 'Bash', input: { command: `echo "QA verdict: APPROVED @ ${r.sha()}"` } }],
  ])
  const res = recordVerdict({ agent_type: 'qa', last_assistant_message: '', agent_transcript_path: path, cwd: r.dir })
  assert.equal(res.recorded, false)
  assert.deepEqual(readApprovals(r.dir, r.sha()), {})
})
