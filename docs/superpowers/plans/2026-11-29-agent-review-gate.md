# Agent Review Gate Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** No PR is created or merged from Claude Code until `qa`, `security`, `reviewer` (and `qa-performance` when relevant) have approved its exact head commit; coverage is enforced by thresholds.

**Architecture:** A `SubagentStop` hook records each gated agent's verdict line into `<git-common-dir>/agent-approvals/<sha>/<agent>`; a `PreToolUse` hook blocks `gh pr create|merge` and the GitHub MCP create/merge tools when approvals for the target SHA are missing. Coverage thresholds live in `vite.config.ts` and a `cargo llvm-cov` flag, run by `verify` and CI.

**Tech Stack:** Node 24 `.mjs` + `node:test` (no dependencies) for hooks; `@vitest/coverage-v8`; `cargo-llvm-cov`; Claude Code 2.1.326 hooks.

**Spec:** `docs/superpowers/specs/2026-11-29-agent-review-gate-design.md`

## Global Constraints

- Verdict lines, exactly (last match in the message wins; SHA is 40 lowercase hex):
  - `QA verdict: APPROVED | REJECTED @ <sha>`
  - `Performance verdict: APPROVED | REJECTED @ <sha>`
  - `Security verdict: APPROVED | REJECTED @ <sha>`
  - `Verdict: MEETS | PARTIALLY MEETS | DOES NOT MEET @ <sha>` (reviewer)
- Approving values: `APPROVED`, and `MEETS` for the reviewer.
- Always required: `qa`, `security`, `reviewer`. `qa-performance` required when the branch diff touches: `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src-tauri/tauri.conf.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/pty/`, `src/App.svelte`, `src/main.ts`, `src/components/Terminal.svelte`.
- A verdict is recorded only if its SHA equals `HEAD` and `git status --porcelain` is empty.
- Approvals live under `git rev-parse --git-common-dir` (shared by worktrees), never in tracked files.
- `SubagentStop` input fields (verified in the 2.1.326 CLI): `agent_type`, `last_assistant_message`, `agent_transcript_path`, `agent_id`, plus the common `cwd`. The record hook always exits 0.
- `PreToolUse` blocks with exit code 2 and the reason on stderr.
- Performance targets: binary < 15 MB, idle RAM < 100 MB with one terminal, cold start < 1 s; regression limit 10 MB RAM or 0.2 s startup over the last table row, confirmed by repeated runs.
- Coverage thresholds = measured baseline rounded down to a whole number. CI runs coverage on the Linux job only.
- Agent definitions in English. Models: `qa`, `security`, `reviewer` Opus; `qa-performance` Sonnet.
- pnpm, never npm. Do not commit generated coverage output.

## Review Focus

1. A report that quotes another agent's verdict line (the reviewer citing QA) must not record an approval for that other agent — only the pattern of the stopping agent's own `agent_type` is read. Test in Task 2.
2. A short or uppercase SHA (`@ 3f71961`) must not record anything: approvals must name the full commit. Test in Task 2.
3. `gh pr create` inside a chain (`git push && gh pr create --fill`) must still be gated; an unrelated command (`gh pr view 12`, `git status`) must pass. Test in Task 3.
4. An agent run in a worktree records into the main repo's approvals (common git dir), so the gate in the main checkout sees it. Test in Task 2.
5. A re-review at the same SHA that now rejects must replace the earlier approval (last verdict wins). Test in Task 2.

---

### Task 1: Coverage thresholds

**Files:**
- Modify: `package.json` (devDependency `@vitest/coverage-v8`, matching the installed `vitest` major; script `"test:coverage": "vitest run --coverage"`)
- Modify: `vite.config.ts` (`test.coverage`: provider `v8`, `include: ['src/**']`, thresholds `lines` and `branches`)
- Modify: `.gitignore` (`coverage/`)
- Modify: `.claude/skills/verify/SKILL.md` (step 2 `pnpm test` → `pnpm test:coverage`; step 3 `cargo test` → `cargo llvm-cov --fail-under-lines <N>`; one-time install note)
- Modify: `.github/workflows/ci.yml` (Linux job: frontend `pnpm test:coverage` in place of `pnpm test` when `all`; backend `cargo llvm-cov --fail-under-lines <N>` in place of `cargo test`, with `taiki-e/install-action@v2` `tool: cargo-llvm-cov`; other OSes unchanged)

- [ ] **Step 1:** `pnpm add -D @vitest/coverage-v8@<vitest major>`; `cargo install cargo-llvm-cov --locked`; `rustup component add llvm-tools-preview`.
- [ ] **Step 2: Measure.** Run `pnpm exec vitest run --coverage` and, in `src-tauri/`, `cargo llvm-cov --summary-only`. Record the `All files` lines/branches % and the `TOTAL` lines %.
- [ ] **Step 3:** Set thresholds to those values rounded down (e.g. 83.7 → 83). Add a one-line comment: `// Ratchet: the measured baseline on 2026-11-29; raise, never lower.`
- [ ] **Step 4: Verify.** `pnpm test:coverage` passes; `cargo llvm-cov --fail-under-lines <N>` passes; lowering a threshold by editing it to 100 makes each fail (then restore).
- [ ] **Step 5:** Update `verify` and `ci.yml` as listed. `git status` shows no `coverage/` or `target/llvm-cov*` files.
- [ ] **Step 6: Commit** `ci: enforce frontend and backend coverage thresholds`.

### Task 2: Verdict parsing and recording

**Files:**
- Create: `.claude/hooks/lib.mjs`
- Create: `.claude/hooks/record-verdict.mjs`
- Test: `.claude/hooks/record-verdict.test.mjs`, `.claude/hooks/fixture.mjs` (temp git repo helper)

**Interfaces — Produces (`lib.mjs`):**
- `GATED_AGENTS: readonly ['qa','qa-performance','security','reviewer']`
- `parseVerdict(agentType: string, message: string): { value: string, sha: string, line: string } | null` — last line matching that agent's pattern; `null` for other agents or no match.
- `isApproving(agentType: string, value: string): boolean`
- `git(args: string[], cwd: string): string` — `execFileSync('git', args, {cwd})`, trimmed.
- `approvalsDir(cwd: string): string` — `<abs git-common-dir>/agent-approvals`.
- `readApprovals(cwd: string, sha: string): Record<string, string>` — agent → stored verdict line.
- `PERF_PATHS: readonly string[]`; `needsPerformance(files: string[]): boolean` — exact match or prefix for entries ending in `/`.

**Interfaces — Produces (`record-verdict.mjs`):**
- `recordVerdict(input: { agent_type: string, last_assistant_message: string, cwd: string }): { recorded: boolean, reason: string }`
- CLI: reads hook JSON from stdin, calls `recordVerdict`, prints `reason` to stderr, exits 0.

**Interfaces — Produces (`fixture.mjs`):** `makeRepo(): { dir: string, sha: () => string, commit: (file: string, text: string) => string }` — temp repo on branch `main` with one commit.

- [ ] **Step 1: Write the failing tests** (`node:test`, `assert/strict`):
  - `parses each agent's line` — `parseVerdict('qa', 'x\nQA verdict: APPROVED @ <40hex>')` → `{value:'APPROVED', sha}`; same for the other three; reviewer `PARTIALLY MEETS` parsed whole.
  - `ignores other agents' lines` — `parseVerdict('reviewer', 'QA verdict: APPROVED @ <sha>')` → `null`; `parseVerdict('dev-frontend', …)` → `null`.
  - `rejects short or uppercase sha` → `null`.
  - `last line wins` — two QA lines, returns the second.
  - `records when sha is HEAD and tree clean` — file `<approvalsDir>/<sha>/qa` contains the line; `recorded: true`.
  - `does not record for a different sha` / `does not record on a dirty tree` — `recorded: false`, reason names the cause, no file.
  - `re-review replaces` — APPROVED then REJECTED at same sha → file holds REJECTED.
  - `worktree records into the common dir` — `git worktree add`, record from it, `readApprovals(mainDir, sha)` sees it.
  - `needsPerformance` — `['src-tauri/src/pty/mod.rs']` → true, `['src/screens/ExerciseList.svelte']` → false, `['package.json']` → true.
- [ ] **Step 2:** `node --test .claude/hooks/` → FAIL (modules missing).
- [ ] **Step 3:** Implement `lib.mjs`, `record-verdict.mjs`, `fixture.mjs` per the interfaces. Write the file with `mkdirSync(..., {recursive:true})` + `writeFileSync`.
- [ ] **Step 4:** `node --test .claude/hooks/` → all pass.
- [ ] **Step 5: Commit** `feat(hooks): record gated agent verdicts per commit`.

### Task 3: The PR gate

**Files:**
- Create: `.claude/hooks/review-gate.mjs`
- Test: `.claude/hooks/review-gate.test.mjs`

**Interfaces — Consumes:** `lib.mjs` (Task 2), `fixture.mjs`.
**Interfaces — Produces:**
- `gateTarget(input: { tool_name: string, tool_input: object }): { action: 'create' | 'merge', pr: string | null } | null` — Bash: `/\bgh\s+pr\s+(create|merge)\b/` on `tool_input.command`; for merge, `pr` = first non-flag argument after `merge` or `null` (current branch). MCP: `tool_name` ending in `__create_pull_request` / `__merge_pull_request`, `pr = String(tool_input.pullNumber)`. Anything else → `null`.
- `checkGate(input, cwd: string, prHead: (pr: string | null, cwd: string) => string): { allow: boolean, message: string }`
  - create: SHA = `HEAD`; problems if tree dirty, no upstream, or `HEAD` ≠ `@{u}`.
  - merge: SHA = `prHead(pr, cwd)`.
  - base = `git merge-base origin/main <sha>`, falling back to `main`; files = `git diff --name-only <base> <sha>`.
  - required = `qa, security, reviewer` + `qa-performance` if `needsPerformance(files)`.
  - message lists each required agent as `ok` / `missing` / `rejected: <line>`, the SHA, and (when performance is required) the matching paths.
- CLI: stdin JSON → `checkGate(input, input.cwd, ghPrHead)` where `ghPrHead` runs `gh pr view [pr] --json headRefOid -q .headRefOid`; exit 2 with `message` on stderr when `!allow`, else exit 0.

- [ ] **Step 1: Write the failing tests:**
  - `gateTarget` — `git push && gh pr create --fill` → create; `gh pr merge 12 --squash` → merge `'12'`; `gh pr merge --squash` → merge `null`; `gh pr view 12` → null; `git status` → null; MCP `mcp__github__merge_pull_request {pullNumber: 7}` → merge `'7'`; `mcp__github__get_me` → null.
  - `blocks create without approvals` — fixture repo with a bare remote as upstream, pushed; `allow: false`, message contains `qa: missing`.
  - `allows create with three approvals` — write records via `recordVerdict`; `allow: true`.
  - `blocks create when HEAD not pushed` / `when tree dirty`.
  - `blocks on a rejected approval` — message contains `rejected`.
  - `requires performance when Cargo.lock changed` — commit touching `src-tauri/Cargo.lock`; three approvals → blocked, `qa-performance: missing`; with the fourth → allowed.
  - `merge uses the PR head` — stub `prHead` returning an approved sha → allowed; returning another → blocked.
- [ ] **Step 2:** `node --test .claude/hooks/` → new tests FAIL.
- [ ] **Step 3:** Implement `review-gate.mjs`.
- [ ] **Step 4:** `node --test .claude/hooks/` → all pass.
- [ ] **Step 5: Commit** `feat(hooks): block PR create and merge without agent approvals`.

### Task 4: Wire the hooks

**Files:**
- Create: `.claude/settings.json`
- Modify: `.claude/skills/verify/SKILL.md` (step 2 adds `node --test .claude/hooks/` → all pass)

- [ ] **Step 1:** `.claude/settings.json`:
  - `hooks.SubagentStop`: one entry, command `node "$CLAUDE_PROJECT_DIR/.claude/hooks/record-verdict.mjs"`.
  - `hooks.PreToolUse`: matcher `Bash|mcp__github__create_pull_request|mcp__github__merge_pull_request`, command `node "$CLAUDE_PROJECT_DIR/.claude/hooks/review-gate.mjs"`.
- [ ] **Step 2: Manual check** (pipe JSON into each script from a clean checkout of this branch): a `gh pr create` Bash input with no approvals → exit 2 with the missing list; `git status` → exit 0; a `SubagentStop` input for `qa` with `QA verdict: APPROVED @ $(git rev-parse HEAD)` → file appears under `$(git rev-parse --git-common-dir)/agent-approvals/`. Delete that file afterwards.
- [ ] **Step 3:** Update `verify`. Run `node --test .claude/hooks/` → pass.
- [ ] **Step 4: Commit** `chore: wire the agent review gate hooks`.

### Task 5: Agents

**Files:**
- Modify: `.claude/agents/qa.md`, `.claude/agents/security.md`, `.claude/agents/reviewer.md`
- Create: `.claude/agents/qa-performance.md`

Content per the spec's "Agents" section; each gated agent:
- first checks `git status --porcelain` is empty, else refuses a verdict and says why;
- scope `git diff main...HEAD` (whole branch);
- ends with its exact verdict line and the full `git rev-parse HEAD`.

- [ ] **Step 1: `qa`** (Opus): flows (e2e + native app), student-side edge cases, regressions, coverage report → missing tests; test files only; follows `.claude/rules/ponytail.md` for the tests it writes (smallest test that proves the case, reuse `e2e/fixtures`); reject rules and out-of-scope list from the spec.
- [ ] **Step 2: `qa-performance`** (Sonnet; tools `Read, Grep, Glob, Bash`): targets and regression limits from Global Constraints; build `pnpm tauri build --bundles app`, `measure-ram.sh` with at least 2 runs, sizes, startup; returns the new `docs/performance.md` row; never edits files; states that noise alone never rejects.
- [ ] **Step 3: `security`** (Opus; tools add `Write`): OWASP Desktop App Top 10 and OWASP Top 10 for LLM Applications; pen testing with payloads written only in the session scratchpad; attacks only on the local app and `~/Documents/CodeArena/`, listing and deleting what it creates; no real API keys sent anywhere; reject rules; boundary with `qa`.
- [ ] **Step 4: `reviewer`**: `@ <sha>` on its verdict; no request/criteria/spec → `DOES NOT MEET` with "no request to judge against".
- [ ] **Step 5: Check** every gated agent's template line matches its `lib.mjs` pattern: for each agent, `parseVerdict(agent, <template line with a real sha>)` is non-null (one-off `node -e`).
- [ ] **Step 6: Commit** `chore: give qa, security and reviewer verdict lines and add qa-performance`.

### Task 6: PR template

**Files:** Modify `.github/pull_request_template.md`

- [ ] **Step 1:** Quality checklist: replace the tests line with `pnpm check`, `pnpm test:coverage`, `pnpm test:e2e`, `cargo clippy --all-targets -- -D warnings`, `cargo llvm-cov` (thresholds pass); replace the 90% coverage line with "Coverage thresholds pass (ratchet)"; delete the `pnpm lint` line.
- [ ] **Step 2:** Add `## Agent approvals` with the four verdict lines (`qa-performance`: `N/A — no performance paths changed` when not required) and `Approved SHA: <sha>`.
- [ ] **Step 3: Commit** `docs: align the PR template with the real checks and agent approvals`.

### Task 7: End-to-end trial

- [ ] **Step 1:** Run `verify` in full (now with coverage and hook tests) → green.
- [ ] **Step 2:** With a clean, pushed branch, attempt `gh pr create --draft --fill` from Claude Code → blocked by the gate listing the missing agents.
- [ ] **Step 3:** Run `qa`, `security`, `reviewer` and `qa-performance` (this branch touches `package.json`, `Cargo.lock` and `tauri.conf.json`) on HEAD; confirm four files appear under the approvals dir.
- [ ] **Step 4:** If any rejects: fix, commit, re-run all four (new SHA). When all approve, `gh pr create` goes through; fill the "Agent approvals" section from the recorded lines. Order when performance is required: run `qa-performance` first, commit its row to `docs/performance.md`, then run all four gated agents on that final SHA (a commit after approval voids it).
