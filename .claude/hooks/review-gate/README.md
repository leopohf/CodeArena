# Agent review gate

No pull request is created or merged from Claude Code until the reviewing agents
have approved the exact commit it contains. Design:
[`docs/superpowers/specs/2026-11-29-agent-review-gate-design.md`](../../../docs/superpowers/specs/2026-11-29-agent-review-gate-design.md).

## How it works

```
reviewing agent finishes ──SubagentStop──▶ record-verdict.mjs ──▶ .git/agent-approvals/<sha>/<agent>
gh pr create / merge     ──PreToolUse───▶ check-pr.mjs ──reads──▶ .git/agent-approvals/<sha>/
                                               └─ blocks (exit 2) unless every required agent approved <sha>
```

1. Each gated agent ends its report with a verdict line for the commit it
   reviewed, e.g. `QA verdict: APPROVED @ <40-char sha>`.
2. When the agent stops, `record-verdict.mjs` stores that line. The harness
   does this from the agent's own message; the main session never writes it.
3. Before a PR is created or merged, `check-pr.mjs` looks up the verdicts for
   the PR's commit and blocks the tool call when any is missing or rejected,
   printing what is missing.

## Who must approve

| Agent | Verdict line | Approves with | Required |
|---|---|---|---|
| `qa` | `QA verdict: … @ <sha>` | `APPROVED` | always |
| `security` | `Security verdict: … @ <sha>` | `APPROVED` | always |
| `reviewer` | `Verdict: … @ <sha>` | `MEETS` | always |
| `qa-performance` | `Performance verdict: … @ <sha>` | `APPROVED` | when the branch touches a path in `PERF_PATHS` (`lib.mjs`): dependencies, `tauri.conf.json`, startup files, the terminal |

## Files

| File | Role |
|---|---|
| `lib.mjs` | Shared: verdict patterns and parsing, the approvals store location, `PERF_PATHS`. |
| `record-verdict.mjs` | `SubagentStop` hook. Finds the verdict line in the agent's own words: its last message or, since subagents hand their report back through a `SubagentHandback` tool call, that call's `message` in the agent transcript (other tool calls are ignored). Records a verdict only when its SHA is `HEAD`; an approval also needs a clean working tree, while a rejection is always recorded so it voids an earlier approval. Always exits 0. |
| `check-pr.mjs` | `PreToolUse` hook (`Bash`, `Write`, `Edit`, `NotebookEdit`, GitHub MCP create/merge). Exit 2 blocks the call; the reason goes to stderr. |
| `tests/` | `node:test` suites on throwaway git repos (`fixture.mjs`). |

## Rules the gate enforces

Creating a PR (`gh pr create` / `gh pr new`, MCP `create_pull_request`):
- clean working tree, `HEAD` pushed and equal to its upstream;
- no `--head` or `--repo`, no `cd` or `git -C` in the command, MCP `head` equal
  to the checked-out branch: the PR must contain the commit that was approved.

Merging (`gh pr merge`, MCP `merge_pull_request`):
- the approvals are checked for the PR's head commit (`gh pr view`);
- `--match-head-commit <approved sha>` (MCP: `sha`) is required, so a push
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
are never committed. A new commit needs new approvals.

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
