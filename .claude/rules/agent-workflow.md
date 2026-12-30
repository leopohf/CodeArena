# Agent workflow

How the main Claude Code session coordinates the agents in `.claude/agents/`.
The main session owns the work: it talks to the user, decides who takes part,
fixes contracts, makes the commits and opens the PR. Agents never talk to each
other or to the user; each reports back to the main session.

```
 user ─▶ main session (decides, fixes the frontend↔backend contract, asks the user)
           │
 1 DEFINE  │  product-owner ─ goal, open questions, acceptance criteria
           │  designer-ux   ─ UX/look proposals for dev-frontend
           │
 2 BUILD   │  dev-frontend (src/, e2e/)   dev-backend (src-tauri/)
           │  main session commits (git-commits.md) and pushes the branch
           │
 3 VALIDATE│  assigned reviewers on the complete solution:
           │  qa · qa-performance  ─▶ commit their output ─▶ security · reviewer
           │      any REJECTED ─▶ back to 2; only affected reviewers re-run
           │
 4 PR      │  gh pr create / gh pr merge --match-head-commit <sha>  (review gate)
```

## 1. Define

- `product-owner` when the request is new, vague or user-facing: it turns it
  into acceptance criteria and open questions. Relay its questions to the user
  before building; never answer them on the user's behalf.
- `designer-ux` when the solution changes what the student sees or does. Its
  proposals go to `dev-frontend` as written.
- Skip this phase for small, well-defined changes (a bug with a clear repro, a
  dependency bump, copy fixes). Say that it was skipped.

## 2. Build

- `dev-frontend` owns `src/`, `e2e/` and root frontend config; `dev-backend`
  owns `src-tauri/`. Neither edits the other's area.
- **Contract first**: when a solution needs a new or changed Tauri command or
  shared type, the main session fixes the contract (command name, arguments,
  return type, errors) and gives it to both devs before they start.
- **Parallel** only when they touch different files and the contract is fixed.
  Only one agent at a time may run Vite/Playwright or the app (port 1420 is
  fixed): `dev-backend` verifies with cargo only.
- Model: devs run on Sonnet; pass `model: opus` for a task that is hard but
  already decided (large refactor, concurrency bug).
- Devs never commit or push. The main session reviews their report, runs the
  `verify` skill, and commits following `.claude/rules/git-commits.md`.

## 3. Validate

Before a PR, assign the reviewers the solution needs and run them on the
complete solution. Details and rules: `.claude/hooks/review-gate/README.md`.

```sh
node .claude/hooks/review-gate/assign.mjs <agent>...   # at least one
```

Choosing reviewers (write the reason for each in the PR description):

| Reviewer | Assign when the solution… |
|---|---|
| `reviewer` | has a request, criteria or spec to judge against: almost always |
| `qa` | changes app code, tests, build or test config, or dependencies |
| `security` | touches `src-tauri/` (execution, AI, terminal, files, commands, CSP, capabilities), HTML rendering in `src/`, dependencies, `.claude/hooks/`, `.claude/settings.json` or CI workflows |
| `qa-performance` | changes dependencies, `tauri.conf.json`, startup (`main.rs`, `lib.rs`, `App.svelte`, `main.ts`), the terminal, or anything likely to grow the binary or RAM |

- Commit and push before reviewing: agents refuse a dirty working tree, and
  verdicts are tied to the commit they reviewed.
- Order: `qa` and `qa-performance` first, then commit what they hand back
  (`qa`'s new tests, `qa-performance`'s row in `docs/performance.md`), then
  `security` and `reviewer` last. Any commit voids `reviewer`'s approval, and
  tests under `src/` or `src-tauri/` void `security`'s: run them first and
  they run twice.
- Pass the `reviewer` the request, the product-owner's criteria or the spec.
- Within each step reviewers can run in parallel: they take turns on port
  1420 through the queue in the `verify` skill. Run `qa-performance` alone
  when the machine is loaded.
- When `qa`'s only rejection was its own new tests, commit them and re-run it
  with the SHA of that rejected commit: it checks only those tests.
- A REJECTED verdict goes back to the dev who owns the area, with the
  reviewer's findings. After the fix, re-run only the reviewers the gate
  reports as missing, rejected or changed.
- Non-blocking findings (Medium/Low, observations) are listed in the PR
  description as follow-ups, not fixed in the same PR unless the user asks.

## 4. Pull request

- Fill `.github/pull_request_template.md`, including Agent approvals.
- `gh pr create` from the checked-out, pushed branch; the gate checks the
  assigned approvals.
- Merge with `gh pr merge <n> --match-head-commit <head sha>`; never `--auto`.
- Pushing, opening and merging PRs are outward-facing: confirm with the user
  first unless they already asked for it.
