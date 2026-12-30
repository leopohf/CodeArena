import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, utimesSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { HOLDER_TTL, WAITER_TTL, done, poll, take } from './port-turn.mjs'

const free = () => false
const busy = () => true
const queue = () => mkdtempSync(join(tmpdir(), 'port-turn-'))
const age = (dir, ticket, ms) => utimesSync(join(dir, ticket), new Date(Date.now() - ms), new Date(Date.now() - ms))

test('turns go in arrival order and pass on when the holder is done', () => {
  const dir = queue()
  const a = take(dir, 'qa', 1)
  const b = take(dir, 'security', 2)
  assert.deepEqual(poll(dir, b, { busy: free }), { turn: false, ahead: 1 })
  assert.equal(poll(dir, a, { busy: free }).turn, true)
  assert.equal(poll(dir, b, { busy: free }).turn, false)
  done(dir, a)
  assert.equal(poll(dir, b, { busy: free }).turn, true)
})

test('the holder keeps its turn while its own server holds the port', () => {
  const dir = queue()
  const a = take(dir, 'qa', 1)
  assert.equal(poll(dir, a, { busy: free }).turn, true)
  assert.equal(poll(dir, a, { busy }).turn, true)
})

test('the first in line waits while the port is held outside the queue', () => {
  const dir = queue()
  const a = take(dir, 'qa', 1)
  assert.deepEqual(poll(dir, a, { busy }), { turn: false, ahead: 0, portHeldOutside: true })
})

test('a waiter that stopped polling is dropped', () => {
  const dir = queue()
  const gone = take(dir, 'designer-ux', 1)
  const b = take(dir, 'qa', 2)
  age(dir, gone, WAITER_TTL + 1000)
  assert.equal(poll(dir, b, { busy: free }).turn, true)
  assert.throws(() => poll(dir, gone), /take a new one/)
})

test('an abandoned turn expires only once the port is free', () => {
  const dir = queue()
  const a = take(dir, 'qa', 1)
  const b = take(dir, 'security', 2)
  poll(dir, a, { busy: free })
  age(dir, a, HOLDER_TTL + 1000)
  assert.equal(poll(dir, b, { busy }).turn, false)
  assert.equal(poll(dir, b, { busy: free }).turn, true)
})
