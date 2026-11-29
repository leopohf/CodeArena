// Writes the fake Tauri backend of the UI tests (e2e/fixtures) as a plain
// browser script, so playwright-cli can load the app without the Rust side.
// Usage, from the repo root: node .claude/skills/verify/mock-script.mjs <out.js>
// Node strips the TypeScript types of the imported fixtures.
import { writeFileSync } from 'node:fs'
import { installTauriMock } from '../../../e2e/fixtures/tauri-mock.ts'
import { defaultScenario } from '../../../e2e/fixtures/scenario.ts'

const out = process.argv[2]
if (!out) throw new Error('usage: mock-script.mjs <out.js>')
writeFileSync(out, `(${installTauriMock.toString()})(${JSON.stringify(defaultScenario())})`)
