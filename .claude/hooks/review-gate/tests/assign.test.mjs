import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readAssignment, writeAssignment } from '../lib.mjs'
import { makeRepo } from './fixture.mjs'

test('stores the assigned reviewers per branch', () => {
  const r = makeRepo()
  assert.equal(readAssignment(r.dir, 'feat/x'), null)
  writeAssignment(r.dir, 'feat/x', ['reviewer', 'qa'])
  assert.deepEqual(readAssignment(r.dir, 'feat/x'), ['reviewer', 'qa'])
  assert.equal(readAssignment(r.dir, 'feat'), null)
})

test('rejects unknown agents and empty assignments', () => {
  const r = makeRepo()
  assert.throws(() => writeAssignment(r.dir, 'b', []), /at least one/)
  assert.throws(() => writeAssignment(r.dir, 'b', ['qa', 'dev-frontend']), /dev-frontend/)
  assert.equal(readAssignment(r.dir, 'b'), null)
})
