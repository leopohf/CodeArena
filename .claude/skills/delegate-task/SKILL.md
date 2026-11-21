---
name: delegate-task
description: Delegate one task of a plan in docs/superpowers/plans/ to an agent in an isolated git worktree, then integrate it with cherry-pick. Use it when a task shares no files with the work you are doing and can run in parallel.
---

# Delegate a task to a worktree

## When

- The task only consumes interfaces that **already exist at HEAD** (or a
  contract fixed in the plan) and does not touch files you are editing.
- It is large enough to pay for the agent's cold start.

## Launch

`Agent` with `isolation: "worktree"`, `subagent_type: "general-purpose"`.
Model: `sonnet` by default (always pass it explicitly; omitting `model`
inherits Opus). Use `opus` only when content needs reasoning the plan does not
already spell out (e.g. computing expected values). The prompt
must include:

1. The plan path and **task number**; read "Global Constraints", the
   contract and only that task. The spec path for context.
2. What already exists and which files show the real API.
3. Strict TDD: tests with the plan's names first, watch them fail for the
   right reason, implement, full suite green.
4. Worktree setup: `npm install` (node_modules is not shared); for cargo,
   `PATH="$HOME/.cargo/bin:$PATH"` (the sandbox may refuse `source`).
5. The plan's exact commits, in English, **no attribution lines**, and
   "do not modify any other file".
6. Match the neighbouring style (TS without semicolons, single quotes; Rust
   with English comments, no `unwrap` outside tests). Everything in English
   except student-facing UI text and messages, which stay in Spanish.
7. A short report: SHAs, branch, test summary line, deviations.

## Integrate

1. Review the agent's code: `git show "<branch>:<path>"` (quoted: in zsh
   `$B:src` applies the `:s` modifier).
2. `git cherry-pick <sha1> <sha2>` in order, keeping the small commits.
3. Reinstall if `package.json` changed and run the `verify` skill.
4. `git worktree remove --force .claude/worktrees/<agent>` and
   `git branch -D <branch>`.
5. A ledger line: `Task N: complete (commits a..b, by agent in worktree,
   cherry-picked; tests: …)` and the agent's decisions as `Ruling:` lines.
