// First-come turn queue for port 1420 (Vite): one agent at a time runs Vite, Playwright or the app.
//   node .claude/skills/verify/port-turn.mjs take <agent>   → prints your ticket
//   node .claude/skills/verify/port-turn.mjs wait <ticket>  → exit 0 on your turn, 3 if still waiting after 9 min
//   node .claude/skills/verify/port-turn.mjs done <ticket>  → leaves the queue
import { execFileSync } from 'node:child_process'
import { mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export const WAITER_TTL = 5 * 60_000 // a waiter that stopped polling this long has left
export const HOLDER_TTL = 30 * 60_000 // a turn not renewed this long, with the port free, was abandoned
const WAIT_LIMIT = 9 * 60_000 // fits in one Bash call (10 min max)
const POLL = 5_000

// The common dir is shared by every worktree, like the review gate approvals.
export function queueDir(cwd = process.cwd()) {
  const common = execFileSync('git', ['rev-parse', '--git-common-dir'], { cwd, encoding: 'utf8' }).trim()
  return join(resolve(cwd, common), 'port-1420-queue')
}

export function portBusy() {
  try {
    execFileSync('lsof', ['-tiTCP:1420', '-sTCP:LISTEN'], { stdio: 'ignore' })
    return true
  } catch {
    return false // lsof exits 1 when nothing listens
  }
}

export function take(dir, agent, now = Date.now()) {
  mkdirSync(dir, { recursive: true })
  const ticket = `${String(now).padStart(15, '0')}-${process.pid}-${agent.replace(/[^\w-]/g, '') || 'agent'}`
  writeFileSync(join(dir, ticket), 'waiting')
  return ticket
}

const state = (dir, t) => readFileSync(join(dir, t), 'utf8')

// One poll: renews `ticket`, drops abandoned tickets ahead of it, and grants the turn
// when it is first in line and nobody outside the queue holds the port.
export function poll(dir, ticket, { now = Date.now(), busy = portBusy } = {}) {
  let mine
  try {
    mine = state(dir, ticket)
  } catch {
    throw new Error(`ticket ${ticket} is not in the queue (expired); take a new one`)
  }
  writeFileSync(join(dir, ticket), mine) // renews its mtime
  let ahead = 0
  for (const t of readdirSync(dir).sort()) {
    if (t === ticket) break
    try {
      const age = now - statSync(join(dir, t)).mtimeMs
      const stale = state(dir, t) === 'granted' ? age > HOLDER_TTL && !busy() : age > WAITER_TTL
      if (stale) rmSync(join(dir, t), { force: true })
      else ahead++
    } catch {
      // removed by its owner meanwhile
    }
  }
  if (ahead > 0) return { turn: false, ahead }
  if (mine === 'granted') return { turn: true, ahead: 0 } // your own server may hold the port
  if (busy()) return { turn: false, ahead: 0, portHeldOutside: true }
  writeFileSync(join(dir, ticket), 'granted')
  return { turn: true, ahead: 0 }
}

export function done(dir, ticket) {
  rmSync(join(dir, ticket), { force: true })
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [cmd, arg] = process.argv.slice(2)
  const dir = queueDir()
  if (cmd === 'take' && arg) console.log(take(dir, arg))
  else if (cmd === 'done' && arg) done(dir, arg)
  else if (cmd === 'wait' && arg) {
    const end = Date.now() + WAIT_LIMIT
    for (;;) {
      const r = poll(dir, arg)
      if (r.turn) {
        console.log('your turn: port 1420 is yours until you run done')
        break
      }
      if (Date.now() >= end) {
        console.log(r.portHeldOutside ? 'still waiting: port 1420 is used outside the queue' : `still waiting: ${r.ahead} ahead`)
        process.exit(3)
      }
      execFileSync('sleep', [String(POLL / 1000)])
    }
  } else {
    console.error('usage: port-turn.mjs take <agent> | wait <ticket> | done <ticket>')
    process.exit(2)
  }
}
