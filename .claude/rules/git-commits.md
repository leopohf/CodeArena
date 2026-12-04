# Git commits

Every commit follows these rules, whoever makes it.

- **English only**: subject and body.
- **Conventional Commits**: `type(scope): subject`, with type one of `feat`,
  `fix`, `chore`, `docs`, `refactor`, `test`, `ci`, `perf`, `style`.
- **Subject**: imperative mood ("add", not "added"), lowercase after the type,
  no trailing period, 72 characters at most.
- **Body** (when the why is not obvious): a blank line after the subject, then
  why the change is needed and anything a reviewer must know, wrapped at 72.
- **Atomic**: one logical change per commit. Do not mix a refactor, a fix and a
  feature; split them. Moves and renames go in their own commit when they are
  large.
- **Every commit works**: it builds and its tests pass, so `git bisect` and
  reverts stay safe.
- **Clean history for review**: no "WIP", "fixup" or "typo" commits in what is
  pushed for review; fold them into the commit they fix before pushing.
- **Nothing that does not belong**: no generated files (`dist/`, `coverage/`,
  `target/`), secrets, local config or debug leftovers.
- **No AI attribution** lines (`Co-Authored-By`, "Generated with …").
- Commits are not gated by the agent review gate; pull requests are.
