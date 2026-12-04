# Agent review gate

No pull request is created or merged from Claude Code until the reviewers
assigned to the solution have approved it. Design:
[`docs/superpowers/specs/2026-11-29-agent-review-gate-design.md`](../../../docs/superpowers/specs/2026-11-29-agent-review-gate-design.md).

## How it works

```
main session decides reviewers ──▶ assign.mjs ──▶ .git/review-assignments/<branch>.json
reviewing agent finishes ──SubagentStop──▶ record-verdict.mjs ──▶ .git/agent-approvals/<sha>/<agent>
gh pr create / merge     ──PreToolUse───▶ check-pr.mjs ──reads both──┘
                                               └─ blocks (exit 2) unless every assigned reviewer approved
```

1. The main session decides which reviewers the solution needs and records it
   for the branch: `node .claude/hooks/review-gate/assign.mjs qa reviewer`
   (at least one; run it again to change it). The PR description lists them
   with the reason; the rest are `N/A — not assigned`.
2. Each assigned agent reviews the **complete solution** (`git diff
   main...HEAD`) and ends its report with a verdict line naming the commit it
   reviewed, e.g. `QA verdict: APPROVED @ <40-char sha>`.
3. When the agent stops, `record-verdict.mjs` stores that line. The harness
   does this from the agent's own message; the main session never writes it.
4. Before a PR is created or merged, `check-pr.mjs` checks every assigned
   reviewer and blocks the tool call when one is missing, rejected or stale,
   printing why.

## When a solution changes after approval

Only the affected reviewers review again. For each assigned reviewer the gate
takes its verdict nearest to the PR's commit (among commits the PR contains, so
a newer rejection beats an older approval and rewritten history voids it) and
lists the files changed since then. The approval still counts when none of them
is in that reviewer's scope (`SCOPES` in `lib.mjs`):

| Agent | Approves with | Scope: a change here needs a new review |
|---|---|---|
| `qa` | `APPROVED` | app code and tests (`src/`, `src-tauri/src/`, `src-tauri/tests/`, `e2e/`), build and test config, dependencies, `tauri.conf.json`, capabilities |
| `security` | `APPROVED` | `src/`, `src-tauri/`, dependencies, `.claude/hooks/`, `.claude/settings.json`, `.github/workflows/` |
| `qa-performance` | `APPROVED` | `PERF_PATHS`: dependencies, `tauri.conf.json`, startup files, the terminal |
| `reviewer` | `MEETS` | any change: it judges whether the solution is what was asked |

## Files

| File | Role |
|---|---|
| `lib.mjs` | Shared: verdict patterns and parsing, the approvals store, reviewer `SCOPES` and `PERF_PATHS`, the nearest-verdict lookup, branch assignments. |
| `assign.mjs` | Command the main session runs to assign the reviewers of the checked-out branch. Rejects unknown agents and empty lists. |
| `record-verdict.mjs` | `SubagentStop` hook. Finds the verdict line in the agent's own words: its last message or, since subagents hand their report back through a `SubagentHandback` tool call, that call's `message` in the agent transcript (other tool calls are ignored). Records a verdict only when its SHA is `HEAD`; an approval also needs a clean working tree, while a rejection is always recorded so it voids an earlier approval. Always exits 0. |
| `check-pr.mjs` | `PreToolUse` hook (`Bash`, `Write`, `Edit`, `NotebookEdit`, GitHub MCP create/merge). Exit 2 blocks the call; the reason goes to stderr. |
| `tests/` | `node:test` suites on throwaway git repos (`fixture.mjs`). |

## Rules the gate enforces

Creating a PR (`gh pr create` / `gh pr new`, MCP `create_pull_request`):
- reviewers assigned to the branch;
- clean working tree, `HEAD` pushed and equal to its upstream;
- no `--head` or `--repo`, no `cd` or `git -C` in the command, MCP `head` equal
  to the checked-out branch: the PR must contain the commit that was approved.

Merging (`gh pr merge`, MCP `merge_pull_request`):
- the approvals are checked for the PR's head commit and the assignment of
  its branch (`gh pr view`);
- `--match-head-commit <head sha>` (MCP: `sha`) is required, so a push
  between the check and the merge cannot slip in;
- `--auto` is refused, since later pushes would merge unapproved.

Always:
- PR-changing `gh api` calls (POST/PUT/PATCH to `pulls`, or `/merge`) are
  refused: use `gh pr create` / `gh pr merge`.
- Any command, or any `Write`/`Edit` whose file path, touches the approvals
  store is refused: only the `SubagentStop` hook writes there.
- Anything that goes wrong while checking a create or merge blocks it (fail
  closed).

Approvals live in the git common dir, so every worktree shares them, and they
are never committed. Assignments live there too, per branch.

## Limits

This is a guard against mistakes, not against a determined or prompt-injected
session. Commands are matched as text, so shell tricks (variables, quoting,
`command gh`, `gh` aliases) can get past it, and anything outside Claude Code
(the GitHub web UI, a terminal) is not gated at all. The enforcing control is
GitHub branch protection on `main`; until it exists, treat this gate as
advisory.

## Testing

```sh
node --test '.claude/hooks/*/tests/*.test.mjs'
```

To try a hook by hand, pipe its input JSON into it, e.g.:

```sh
echo '{"tool_name":"Bash","tool_input":{"command":"gh pr create --fill"},"cwd":"'"$PWD"'"}' \
  | node .claude/hooks/review-gate/check-pr.mjs; echo "exit $?"
```
