# Agent review gate for pull requests — Design

Date: 2026-11-29
Status: approved and implemented (2026-11-29); amended the same day, see below.

## Amendments (2026-11-29, user decisions)

These override the sections below where they disagree.

1. **Approval is of the complete solution.** Reviewers judge the whole branch
   (`git diff main...HEAD`); the SHA only identifies which version they
   approved. When the solution changes after approval, **only the affected
   reviewers review again**: an approval still counts for a later commit when
   nothing in that reviewer's scope (`SCOPES` in `lib.mjs`) changed since the
   approved commit, and the approved commit is an ancestor of the new one. The
   `reviewer` is affected by any change. The agent's verdict nearest to the PR
   head wins, so a newer rejection beats an older approval.
2. **Reviewers are assigned per solution by the main session**, not always
   required: `node .claude/hooks/review-gate/assign.mjs <agents>` records them
   for the branch, at least one. The gate requires exactly the assigned ones
   and blocks a PR whose branch has no assignment. There is no path-based
   minimum: `PERF_PATHS` now only defines `qa-performance`'s scope. The PR
   description says why each reviewer was assigned.
3. **Commits follow git best practices and are always in English**:
   `.claude/rules/git-commits.md`. Commits are still not gated.

Also changed during implementation: a rejection is recorded even on a dirty
tree (only approvals need a clean one); verdicts are read from the agent's
`SubagentHandback` message in its transcript; the hook tests run with
`node --test '.claude/hooks/*/tests/*.test.mjs'`.

## Intent

Every pull request is a complete solution, and none is opened or merged until
the reviewing agents have approved exactly that code. The approval must not
depend on the main Claude session remembering to ask, nor be something it can
write itself.

Today the agents in `.claude/agents/` exist but nothing requires them: the main
session decides whether to run them, and their verdicts are free text.

## Goals

- `qa`, `security` and `reviewer` approve every PR; `qa-performance` approves the
  PRs whose diff can affect performance.
- An approval is tied to one commit SHA. Any new commit voids it.
- Claude Code refuses to create or merge a PR without the approvals for its head.
- Each agent has one clear question, with no overlap:
  - `qa`: does it work for the student? (flows, edge cases, regressions, tests)
  - `qa-performance`: does it keep the performance targets?
  - `security`: can it be abused? (OWASP, pen testing, vulnerabilities)
  - `reviewer`: is it what was asked?
- Coverage is measured by tools and enforced by a threshold, not by an agent.
- The PR template asks only for checks that exist in this project.

## Non-goals

- Gating commits. Agents review complete solutions; commits stay free.
- Gating PRs created outside Claude Code (GitHub web, a human with `gh`). That
  needs GitHub branch protection with a required status, a later step.
- Agents posting reviews to GitHub or having GitHub write access.
- A UI designer split (decided: keep `designer-ux` as is).

## Anti-goals

- A gate the main session can satisfy by writing a file or saying "approved".
- An approval that survives a change to the code it approved.
- `qa` and `security` reporting the same finding twice.
- Rejecting on measurement noise (builds vary by about ±10 MB RAM).
- A coverage number nobody can reproduce, like the current template's "90%".

## Approaches considered

| | How | Verdict |
|---|---|---|
| A. Written rule | `.claude/rules/` says "never open a PR without approvals" | Rejected: depends on the session's discipline |
| **B. Claude Code hooks** | A hook records each agent's verdict when it stops; another blocks PR create/merge without them | **Chosen**: enforced by the harness, no GitHub permissions |
| C. GitHub reviews + branch protection | Agents post reviews; protection requires them | Deferred: needs GitHub write access for agents; can be added on top of B |

The gate applies to PRs, not commits (user's decision): agents judge complete
solutions.

## Agents

All definitions in English. Models: `qa`, `security`, `reviewer`,
`product-owner` on Opus; `qa-performance`, `dev-*`, `designer-ux` on Sonnet.

### Verdict line (all gated agents)

The last line of each report, exactly:

| Agent | Line | Approval value |
|---|---|---|
| `qa` | `QA verdict: APPROVED \| REJECTED @ <sha>` | `APPROVED` |
| `qa-performance` | `Performance verdict: APPROVED \| REJECTED @ <sha>` | `APPROVED` |
| `security` | `Security verdict: APPROVED \| REJECTED @ <sha>` | `APPROVED` |
| `reviewer` | `Verdict: MEETS \| PARTIALLY MEETS \| DOES NOT MEET @ <sha>` | `MEETS` |

`<sha>` is `git rev-parse HEAD` at the time of the review. The scope is the
whole branch: `git diff main...HEAD`. Each agent first checks the working tree
is clean (`git status --porcelain` empty); if not, it refuses to give a verdict,
since uncommitted code is not what the PR will contain.

### `qa` (changed)

Scope: everything about testing except performance and security.
- Flows: Playwright e2e with the fake backend; the native app (screenshots and
  clicks as in `verify`) for what e2e cannot reach.
- Edge cases a student can hit without intent: empty or huge input, missing
  JDK/Node, compile errors, infinite loops (the student must see a timeout and
  the app must not hang), AI failures, empty states.
- Regressions in callers; macOS/Windows/Linux differences.
- Coverage: reads the coverage report to find what the change left uncovered
  and writes the missing tests. It does not judge the percentage (the threshold
  does).
- Writes test files only; never production code.

Rejects when: `verify` fails (which includes the coverage threshold), a High or
Critical bug, or new non-trivial logic without a test. Medium and Low bugs are
reported, not blocking.

Out of scope, left to others: anything that needs adversarial input
(`security`), performance measurement (`qa-performance`).

### `qa-performance` (new, Sonnet)

Scope: the targets in `docs/performance.md` (design §3): binary < 15 MB, idle
RAM < 100 MB with one terminal, cold start < 1 s; enforced on macOS.
- Builds `pnpm tauri build --bundles app`, measures with
  `.claude/skills/verify/measure-ram.sh` (several runs), binary and `.app` size,
  startup time, and compares with the last row of the table.
- Read-only on the repo: it reports the new table row; the main session adds it
  to `docs/performance.md` in the PR.

Rejects when: a target is exceeded, or a regression beyond the documented noise
(more than 10 MB RAM or 0.2 s startup over the last row, confirmed by repeated
runs). Noise alone never rejects.

Required when the branch diff touches any of: `src-tauri/Cargo.toml`,
`src-tauri/Cargo.lock`, `package.json`, `pnpm-lock.yaml`,
`src-tauri/tauri.conf.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`,
`src-tauri/src/pty/`, `src/App.svelte`, `src/main.ts`,
`src/components/Terminal.svelte`. This list lives in one place (the gate
script) and is printed when the gate blocks.

### `security` (changed)

Scope: OWASP, pen testing and vulnerability review.
- OWASP lists that fit a desktop app with AI: the OWASP Desktop App Security
  Top 10 and the OWASP Top 10 for LLM Applications (prompt injection ending in
  executed code is this app's top risk: `ai/` generates exercises that
  `execution/` runs).
- Pen testing: crafts payloads (tampered exercise, `../` paths, injected AI
  output, malformed config) and runs them against the local app or its
  backend tests. A working proof of concept becomes a finding with repro steps.
- Vulnerability review: `cargo audit`, `pnpm audit`, the code, CSP,
  capabilities, secret handling.
- Write access, by instruction, only in the session scratchpad. Attacks only
  against the local app and `~/Documents/CodeArena/`; every artifact it creates
  there is listed and deleted at the end. No requests to external services
  with real API keys.

Rejects when: a Critical or High finding, or a known vulnerability in a
dependency that has a fix. Medium/Low findings and "unmaintained" warnings are
reported, not blocking.

Boundary with `qa`: if the failure only happens with input an attacker crafts,
it is `security`'s; if a student can trigger it without intent, it is `qa`'s.

### `reviewer` (changed)

Adds: the `@ <sha>` on its verdict line; if it receives neither the request,
the product-owner criteria nor a spec, it answers `DOES NOT MEET` with the
reason "no request to judge against" instead of guessing.

## Coverage

- Install `@vitest/coverage-v8` (dev dependency) and `cargo-llvm-cov` (cargo
  tool, plus the `llvm-tools-preview` rustup component).
- Measure the current coverage first. Set each threshold (frontend lines and
  branches in `vite.config.ts`; backend lines via `cargo llvm-cov
  --fail-under-lines`) to the measured value rounded down to the nearest whole
  number. A ratchet, not an arbitrary 90%. *(Claude's call; raising it later is
  a one-line change.)*
- `verify` runs both with coverage instead of the plain test runs, so the
  threshold blocks locally. CI runs coverage on the Linux job only *(Claude's
  call: coverage does not vary by OS, and llvm-cov is slow)*.

## The gate (hooks)

In `.claude/settings.json`, scripts in `.claude/hooks/`, written in Node (`.mjs`,
no dependencies) *(Claude's call: Node is already required by the project)*.

### 1. Record — `SubagentStop`

When an agent stops, `review-gate/record-verdict.mjs`:
1. Reads the stopped agent's type and final message from the hook input. If
   the type is not one of the four gated agents, it exits.
2. Finds the verdict line; extracts value and SHA.
3. Records only if the SHA equals the current `HEAD` and the working tree is
   clean; otherwise it records nothing and prints why.
4. Writes `.git/agent-approvals/<sha>/<agent>` with the verdict line. Inside
   `.git/`, so it is never committed and never edited by tracked files.

**To verify first:** that the `SubagentStop` input carries the agent type and
its final message or transcript path. Fallback if it does not: read the last
assistant message from the agent transcript JSONL the input points to, and the
agent type from that transcript. If neither is possible, stop and bring it back
to the user before building anything else.

### 2. Enforce — `PreToolUse`

`review-gate/check-pr.mjs` runs before:
- Bash commands that contain `gh pr create` or `gh pr merge`;
- `mcp__github__create_pull_request` and `mcp__github__merge_pull_request`.

It resolves the SHA that would be reviewed:
- create: local `HEAD`; it also requires a clean tree and `HEAD` pushed
  (equal to its upstream), so the PR contains exactly the approved commit;
- merge: the PR's head (`gh pr view <n> --json headRefOid`).

Then it requires `APPROVED`/`MEETS` records for `qa`, `security` and
`reviewer` at that SHA, plus `qa-performance` when `git diff --name-only
main...<sha>` matches the performance paths. Missing or rejected → it blocks the
call (exit 2) with the list of what is missing and why. All present → allows.

### Tests

`node --test .claude/hooks/` with a fixture git repo in a temp dir: verdict
parsing, wrong SHA, dirty tree, unpushed HEAD, missing approval, rejected
approval, performance paths on/off, MCP and Bash inputs, unrelated Bash
commands pass through. `verify` gains this step.

## PR template

Fix `.github/pull_request_template.md`:
- Replace `pnpm test` / `mvn verify` with the real checks (`pnpm check`,
  `pnpm test`, `pnpm test:e2e`, `cargo clippy`, `cargo test`), the coverage
  line with "coverage thresholds pass", and drop `pnpm lint` (no linter
  exists).
- Add an **Agent approvals** section: the four verdict lines (performance:
  "N/A" when not required) and the SHA they approve.

## Workflow after this

```
product-owner ─▶ designer-ux ─▶ dev-frontend / dev-backend ─▶ commits
   ─▶ qa + security + reviewer (+ qa-performance)  ── any REJECTED ─▶ back to dev
   ─▶ all approved @ HEAD ─▶ push ─▶ gh pr create (gate) ─▶ CI ─▶ gh pr merge (gate)
```

## Left to the builder

- Exact wording of the agent prompts within the rules above.
- How to parse the `gh pr create`/`merge` invocation (flags, PR number or URL).
- How the startup time is measured (reuse the method behind the existing table
  if one is documented; otherwise time to first window, documented in
  `docs/performance.md`).

## Calls made by Claude (check these)

- Coverage thresholds start at the measured baseline, not 90%.
- Coverage runs in CI on Linux only.
- Hooks in Node `.mjs` with `node --test`.
- Performance regression limits: 10 MB RAM, 0.2 s startup over the last row.
- `qa-performance` does not edit `docs/performance.md`; the main session adds
  the row.
- Agents refuse a verdict on a dirty working tree.
