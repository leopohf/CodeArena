# Claude Code hooks

Scripts that Claude Code runs on its own at certain events of a session, wired
in [`.claude/settings.json`](../settings.json). Each folder is one feature and
documents itself.

| Folder | Event | What it does |
|---|---|---|
| [`review-gate/`](review-gate/README.md) | `SubagentStop` | Records the verdict of each reviewing agent (`qa`, `qa-performance`, `security`, `reviewer`) for the commit it reviewed. |
| | `PreToolUse` | Blocks creating or merging a pull request until the reviewers assigned to the solution (`assign.mjs`) have approved it; after a change only the affected ones review again. Also blocks writes to the approvals store. |

## Conventions

- One folder per feature: its scripts, a `README.md`, and a `tests/` folder.
- Node `.mjs` with no dependencies; Node is already required by the project.
- Tests run with `node --test '.claude/hooks/*/tests/*.test.mjs'`, which the
  `verify` skill includes.
- Hooks run on the developer's machine on every matching tool call: treat
  changes here as security-sensitive and have the `security` agent review them.
